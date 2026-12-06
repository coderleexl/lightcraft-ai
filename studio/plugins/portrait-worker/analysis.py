"""Local detection and parsing on a fixed, neutral development of the photo."""
from pathlib import Path
import os
import tempfile

import cv2
import numpy as np
import onnxruntime as ort

ROOT = Path(__file__).resolve().parent


def read_image(path):
    image = cv2.imdecode(np.fromfile(path, np.uint8), cv2.IMREAD_COLOR | cv2.IMREAD_ANYDEPTH)
    if image is None:
        raise ValueError("无法读取显影图像")
    return image


def session(name):
    options = ort.SessionOptions()
    options.intra_op_num_threads = min(4, os.cpu_count() or 1)
    return ort.InferenceSession(str(ROOT / name), options, providers=["CPUExecutionProvider"])


def cache_arrays(path, create):
    if not path.exists():
        arrays = create()
        with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
            try:
                np.savez_compressed(tmp, **arrays)
                tmp.close()
                os.replace(tmp.name, path)
            finally:
                Path(tmp.name).unlink(missing_ok=True)
    with np.load(path, allow_pickle=False) as archive:
        return {k: archive[k] for k in archive.files}


def parse_faces(proxy):
    image = read_image(proxy)
    if image.dtype == np.uint16:
        image = (image >> 8).astype(np.uint8)
    h, w = image.shape[:2]
    detector = cv2.FaceDetectorYN_create(str(ROOT / "yunet.onnx"), "", (w, h), 0.82)
    _, detections = detector.detect(image)
    boxes, masks, points = [], [], []
    if detections is not None:
        parser = session("parsing.onnx")
        for x, y, fw, fh, *_ in detections:
            side = max(fw, fh) * 2.0
            cx, cy = x + fw * 0.5, y + fh * 0.64
            left, top = max(0, round(cx-side/2)), max(0, round(cy-side/2))
            right, bottom = min(w, round(cx+side/2)), min(h, round(cy+side/2))
            if min(right-left,bottom-top) < 24:
                continue
            crop = cv2.resize(image[top:bottom,left:right], (512,512))
            rgb = crop[:,:,::-1].astype(np.float32)/255
            tensor = (rgb-np.array([.485,.456,.406],np.float32))/np.array([.229,.224,.225],np.float32)
            output = parser.run([parser.get_outputs()[0].name], {parser.get_inputs()[0].name: tensor.transpose(2,0,1)[None]})[0]
            mask = np.argmax(output[0],axis=0).astype(np.uint8)
            if np.count_nonzero(mask == 1) < 120:
                continue
            # Keep this detection's skin component, avoiding a neighbouring face in an overlapping crop.
            count, cc, stats, _ = cv2.connectedComponentsWithStats(np.uint8(mask==1))
            if count > 1:
                tx = np.clip(int((x+fw*.5-left)/(right-left)*mask.shape[1]),0,mask.shape[1]-1)
                ty = np.clip(int((y+fh*.55-top)/(bottom-top)*mask.shape[0]),0,mask.shape[0]-1)
                scores = [stats[i,4] / (1+((stats[i,0]+stats[i,2]/2-tx)**2+(stats[i,1]+stats[i,3]/2-ty)**2)/1000) for i in range(1,count)]
                mask[(mask==1)&(cc!=1+int(np.argmax(scores)))]=0
            boxes.append([left/w,top/h,right/w,bottom/h])
            masks.append(mask)
            points.append([round(float((x+fw*.5)/w)*10000), round(float((y+fh*.5)/h)*10000)])
    return {"boxes":np.array(boxes,np.float32).reshape(-1,4),"labels":np.array(masks,np.uint8), "points":np.clip(np.array(points,dtype=int).reshape(-1,2),0,10000)}


def bounds(box, shape):
    h,w = shape[:2]
    return tuple(np.rint(box*np.array([w,h,w,h])).astype(int))


def blend_maps(proxy, boxes):
    image = read_image(proxy)
    scale = np.iinfo(image.dtype).max
    net = session("retouch_generator.onnx")
    maps = []
    for box in boxes:
        l,t,r,b = bounds(box,image.shape)
        rgb = cv2.resize(image[t:b,l:r],(512,512))[:,:,::-1].astype(np.float32)/scale
        params = net.run(None,{net.get_inputs()[0].name:(rgb*2-1).transpose(2,0,1)[None]})[0]
        maps.append(params[0].transpose(1,2,0)[:,:,::-1].astype(np.float16))
    return {"maps":np.array(maps)}
