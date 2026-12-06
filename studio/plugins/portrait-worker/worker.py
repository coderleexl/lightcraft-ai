"""Apply a portrait recipe after LightCraft development. All inference stays local."""
import json
from pathlib import Path
import sys

import cv2
import numpy as np

from analysis import blend_maps, bounds, cache_arrays, parse_faces, read_image
from color import grade
from face_tools import face_edits


def feather(mask):
    # Feather inside the classified region so eyes, glasses and hair remain protected.
    return mask * cv2.GaussianBlur(mask,(0,0),2)


def reduce_spots(image,skin):
    small=np.round(image*255).astype(np.uint8)
    gray=cv2.cvtColor(small,cv2.COLOR_BGR2GRAY)
    median=cv2.medianBlur(gray,9).astype(np.float32)
    redness=small[:,:,2].astype(np.float32)-small[:,:,1]
    candidates=((median-gray>11) & (redness>cv2.GaussianBlur(redness,(0,0),5)+3) & (skin>.92)).astype(np.uint8)
    n,cc,stats,_=cv2.connectedComponentsWithStats(candidates)
    allowed=np.zeros(n,np.uint8)
    for i in range(1,n):
        w,h,area=stats[i,2:]
        if 3<=area<=85 and max(w,h)<=14 and max(w,h)<3*min(w,h):
            allowed[i]=1
    mask=cv2.dilate(allowed[cc],np.ones((3,3),np.uint8))*(skin>.85)
    if not mask.any():
        return image
    restored=cv2.inpaint(small,mask,3,cv2.INPAINT_TELEA).astype(np.float32)/255
    return np.where(mask[:,:,None]>0,restored,image)


def fold_correction(image,skin,neck,labels,p):
    # Local dark creases below the eyes / beside the mouth, and across the neck.
    y,x=np.indices(skin.shape,np.float32)
    zone=np.zeros_like(skin)
    for eyes in (4,5):
        yy,xx=np.where(labels==eyes)
        if xx.size:
            width=max(float(np.ptp(xx)),8)
            zone=np.maximum(zone,np.exp(-((x-xx.mean())/(width*1.1))**2-((y-yy.mean()-width*.65)/(width*.55))**2))
    yy,xx=np.where(np.isin(labels,[11,12,13]))
    if xx.size:
        span=max(float(np.ptp(xx)),12)
        for side in (-1,1):
            centre=xx.mean()+side*(.54*span+.20*(y-yy.mean()))
            zone=np.maximum(zone,np.exp(-((x-centre)/(.20*span))**2-((y-yy.mean()+.2*span)/(.60*span))**2))
    gray=cv2.cvtColor(image,cv2.COLOR_BGR2GRAY)
    dark=np.clip(cv2.GaussianBlur(gray,(0,0),5)-gray,0,.055)
    amount=skin*zone*p["folds"]/100 + neck*p["neck_lines"]/100
    return image+(dark*amount*.8)[:,:,None]


def displacement(labels,p):
    face=np.isin(labels,[1,2,3,4,5,6,7,8,10,11,12,13]).astype(np.uint8)
    y,x=np.where(face)
    if not len(x):
        return np.zeros(face.shape,np.float32)
    top, bottom=np.percentile(y,[1,99])
    yy,xx=np.indices(face.shape,np.float32)
    t=(yy-top)/max(bottom-top,1)
    left=np.argmax(face,axis=1).astype(np.float32)
    right=face.shape[1]-1-np.argmax(face[:,::-1],axis=1).astype(np.float32)
    valid=face.any(axis=1)
    for line in (left,right):
        line[:]=np.interp(np.arange(len(line)),np.flatnonzero(valid),line[valid])
    width=max(float(np.percentile((right-left)[valid],85)),12)
    def edge(line,sign):
        smooth=cv2.GaussianBlur(line[:,None],(1,0),sigmaX=0,sigmaY=6).reshape(-1)
        move=(p["temples"]*.00036*np.exp(-((t-.29)/.14)**2)
              -p["cheeks"]*.00040*np.exp(-((t-.53)/.15)**2)
              -p["jaw"]*.00049*np.exp(-((t-.79)/.17)**2))*sign*width
        move+=(smooth-line)*(p["contour"]/100)*np.exp(-((t-.56)/.36)**4)
        return move[:,None]*np.exp(-((xx-line[:,None])/(width*.13))**2)
    field=edge(left,-1)+edge(right,1)
    # Anchor distant background and features; smoothly taper local displacements.
    outside=cv2.distanceTransform(1-face,cv2.DIST_L2,3)
    support=np.clip(1-outside/(width*.08),0,1)**2
    protect=np.isin(labels,[2,3,4,5,6,10,11,12,13]).astype(np.uint8)
    clearance=cv2.distanceTransform(1-protect,cv2.DIST_L2,3)
    return (field*support*np.clip(clearance/(width*.05),0,1)).astype(np.float32)


def apply_roi(original,labels,blend,p,overlay):
    height,width=original.shape[:2]
    dtype=original.dtype
    maximum=np.iinfo(dtype).max
    # Calculate a correction at parsing resolution, then apply to the original pixels.
    base=cv2.resize(original,(512,512),interpolation=cv2.INTER_AREA).astype(np.float32)/maximum
    skin=feather((labels==1).astype(np.float32))
    neck=feather((labels==14).astype(np.float32))
    work,before,after=grade(base,skin,neck,p)
    spot_amount = max(p["blemish"], p.get("spot_strength", 0)/100)
    if spot_amount:
        spot_skin = skin.copy()
        if p.get("beard_guard"):
            spot_skin *= np.clip((cv2.cvtColor(base, cv2.COLOR_BGR2GRAY)-.13)/.22, 0, 1)
        if p.get("makeup_guard"):
            spot_skin *= 1-np.clip((base.max(2)-base.min(2)-.22)*4,0,1)
        work += (reduce_spots(work,spot_skin)-work)*spot_amount
    if p["smooth"] and blend is not None:
        strength=p["smooth"]/100
        residual=(2*blend.astype(np.float32)-1)*work*(1-work)
        detail=work-cv2.GaussianBlur(work,(0,0),1.1)
        work=work+strength*skin[:,:,None]*(residual-detail*(1-p["pores"]/100))
    if p["folds"] or p["neck_lines"]:
        work=fold_correction(work,skin,neck,labels,p)
    # Grade and smoothing affect only skin. The next pass has independent eye, lip and hair masks.
    work = np.where(((skin+neck)>0)[:,:,None], work, base)
    work, field = face_edits(work, labels, p, skin)
    delta = (work-base).astype(np.float32)
    if overlay:
        alpha=.48*(skin+neck)[:,:,None]
        color=np.where((skin>0)[:,:,None],np.float32([.34,.78,.17]),np.float32([.9,.56,.1]))
        delta=(work*(1-alpha)+color*alpha)-base
    output=original.copy()
    # Resize just the correction and process rows in strips to bound float memory on large RAWs.
    y,x=np.ogrid[:height,:width]
    mx=((x+.5)*512/width-.5).astype(np.float32)
    for start in range(0,height,256):
        stop=min(start+256,height)
        my=((y[start:stop]+.5)*512/height-.5).astype(np.float32)
        xx,yy=np.broadcast_arrays(mx,my)
        add=cv2.remap(delta,xx,yy,cv2.INTER_LINEAR,borderMode=cv2.BORDER_REPLICATE)
        output[start:stop]=np.clip(np.rint(original[start:stop].astype(np.float32)+maximum*add),0,maximum).astype(dtype)
    if any(p[k] for k in ("temples","cheeks","jaw","contour")):
        field[:,:,0] -= displacement(labels,p)
    if np.any(field):
        warped=np.empty_like(output)
        for start in range(0,height,256):
            stop=min(start+256,height)
            yy,xx=np.broadcast_arrays(((y[start:stop]+.5)*512/height-.5).astype(np.float32),mx)
            shift=cv2.remap(field,xx,yy,cv2.INTER_LINEAR,borderMode=cv2.BORDER_REPLICATE)
            mapx=np.arange(width,dtype=np.float32)[None,:] + shift[:,:,0]*(width/512)
            mapy=np.arange(start,stop,dtype=np.float32)[:,None] + shift[:,:,1]*(height/512)
            warped[start:stop]=cv2.remap(output,mapx,mapy,cv2.INTER_LINEAR,borderMode=cv2.BORDER_REPLICATE)
        output=warped
    return output,before,after


def run(developed, target, proxy, recipe, overlay):
    geometry=cache_arrays(proxy.with_suffix(".faces.npz"),lambda:parse_faces(proxy))
    boxes=geometry["boxes"]
    if not len(boxes):
        raise ValueError("未检测到可处理的人脸。可重置人像参数后导出原显影结果。")
    maps=cache_arrays(proxy.with_suffix(".blend.npz"),lambda:blend_maps(proxy,boxes))["maps"] if recipe["smooth"] else [None]*len(boxes)
    image=read_image(developed)
    deltas=[]
    for box,labels,blend in zip(boxes,geometry["labels"],maps):
        l,t,r,b=bounds(box,image.shape)
        if l>=r or t>=b:
            continue
        roi,before,after=apply_roi(image[t:b,l:r],labels,blend,recipe,overlay)
        image[t:b,l:r]=roi
        if before is not None:
            deltas.append((before,after))
    ext=target.suffix.lower()
    if ext in (".jpg",".jpeg"):
        if image.dtype==np.uint16:
            image=np.rint(image/257).astype(np.uint8)
        options=[cv2.IMWRITE_JPEG_QUALITY,94]
    else:
        options=[cv2.IMWRITE_TIFF_COMPRESSION,1] if ext==".tif" else []
    ok,data=cv2.imencode(ext,image,options)
    if not ok:
        raise OSError("编码失败")
    data.tofile(target)
    means=np.mean(deltas,axis=0).tolist() if deltas else [None,None]
    return dict(faces=len(boxes),delta_before=means[0],delta_after=means[1])


if __name__=="__main__":
    try:
        args=sys.argv[1:]
        print(json.dumps(run(Path(args[0]),Path(args[1]),Path(args[2]),json.loads(args[3]),args[4]=="mask")))
    except Exception as exc:
        print(str(exc),file=sys.stderr)
        sys.exit(1)
