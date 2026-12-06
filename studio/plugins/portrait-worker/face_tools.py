"""Local corrections at face-parsing resolution, in the coordinate frame of the eyes."""
import cv2
import numpy as np


def soft_label(labels, ids):
    mask = np.isin(labels, ids).astype(np.float32)
    return mask * cv2.GaussianBlur(mask, (0, 0), 1.2)


def feature(labels, ids):
    y, x = np.where(np.isin(labels, ids))
    if len(x) < 5:
        return None
    return np.float32([np.median(x), np.median(y)])


def face_frame(labels):
    eyes = [feature(labels, [4]), feature(labels, [5])]
    left, right = sorted(eyes, key=lambda p: p[0]) if all(p is not None for p in eyes) else (None, None)
    y, x = np.where(labels == 1)
    if not len(x):
        return None
    if left is not None and np.linalg.norm(right - left) > 8:
        width = float(np.linalg.norm(right - left))
        axis = (right - left) / width
        origin = (left + right) * .5
    else:
        width = max(float(np.percentile(x, 95) - np.percentile(x, 5)) * .58, 10)
        axis = np.float32([1, 0])
        origin = np.float32([np.median(x), np.percentile(y, 38)])
    down = np.float32([-axis[1], axis[0]])
    yy, xx = np.indices(labels.shape, np.float32)
    u = ((xx - origin[0])*axis[0] + (yy - origin[1])*axis[1]) / width
    v = ((xx - origin[0])*down[0] + (yy - origin[1])*down[1]) / width
    return u, v, width, axis, down


def ellipse(x, y, cx, cy, rx, ry):
    return np.exp(-((x-cx)/rx)**2 - ((y-cy)/ry)**2)


def face_edits(image, labels, params, skin):
    """Return a colour correction and a backward sampling offset, in parser pixels."""
    frame = face_frame(labels)
    field = np.zeros((*labels.shape, 2), np.float32)
    if frame is None:
        return image, field
    u, v, scale, axis, down = frame
    value = lambda key: float(params.get(key, 0)) / 100
    zone = lambda cx, cy, rx, ry: ellipse(u, v, cx, cy, rx, ry)
    lum = cv2.cvtColor(image, cv2.COLOR_BGR2GRAY)
    fine = lum - cv2.GaussianBlur(lum, (0, 0), max(.8, scale*.023))
    middle = lum - cv2.GaussianBlur(lum, (0, 0), max(2, scale*.10))
    face = skin.copy()
    if params.get("beard_guard"):
        face *= 1 - np.clip((.42-lum)*5, 0, 1)*np.clip((v-.42)*4, 0, 1)
    if params.get("makeup_guard"):
        chroma = image.max(2) - image.min(2)
        face *= 1 - np.clip((chroma-.18)*4, 0, 1)
    # Creases and under-eye shadows are corrected only where darker than their surroundings.
    crease = np.clip(-middle, 0, .085)
    under = zone(-.5,.20,.30,.14) + zone(.5,.20,.30,.14)
    naso = np.zeros_like(lum)
    for side, key in [(-1,"fold_l"), (1,"fold_r")]:
        naso += value(key) * np.exp(-((u-side*(.25+.23*(v-.35)))/.12)**2 - ((v-.69)/.34)**2)
    wrinkle = (value("forehead_lines")*zone(0,-.54,.77,.32) +
               value("glabella")*zone(0,-.18,.17,.22) +
               value("crow_feet")*(zone(-.76,.05,.22,.18)+zone(.76,.05,.22,.18)) +
               value("nose_lines")*zone(0,.19,.13,.24) + naso)
    wrinkle += (value("cheek_lines")*(zone(-.70,.55,.26,.32)+zone(.70,.55,.26,.32)) +
                value("marionette")*(zone(-.34,1.04,.15,.24)+zone(.34,1.04,.15,.24)) +
                value("mouth_lines")*zone(0,.89,.43,.21))
    volume = value("volume_all") * .38
    relief = np.zeros_like(lum)
    for key, centres, radius in [
            ("volume_forehead",[(0,-.49)],(.64,.32)), ("volume_mid",[(-.32,.42),(.32,.42)],(.30,.28)),
            ("volume_cheek",[(-.70,.57),(.70,.57)],(.26,.31)), ("volume_nose",[(-.20,.59),(.20,.59)],(.13,.18)),
            ("volume_orbit",[(-.5,.10),(.5,.10)],(.28,.17)), ("volume_brow",[(-.52,-.22),(.52,-.22)],(.34,.13)),
            ("volume_chin",[(0,1.22)],(.28,.20)), ("volume_mouth",[(-.33,.91),(.33,.91)],(.14,.15))]:
        amount = volume + value(key)
        if amount:
            for cx,cy in centres:
                relief += amount * zone(cx,cy,*radius)
    gain = .095*relief*(1-lum) + crease*wrinkle + under*(value("dark_circle")*np.clip(.56-lum,0,.26)*.30 +
                                  value("eye_bags")*crease*.9)
    gain += -fine*value("nose_pores")*zone(0,.43,.30,.21)*.8
    gain += (-np.maximum(middle,0)*value("shine")*.95 -
             middle*value("skin_even")*.82 + middle*value("skin_depth")*.65 +
             fine*value("skin_texture")*.9)
    gain += np.clip((lum-.37)*1.9,0,1)*(.075*value("skin_gloss"))
    gain += .10*value("skin_white")*(1-lum)
    gain += .18*value("fill_light")*(1-lum)**1.5
    gain += value("shadow_soft")*(np.clip(.55-lum,0,1)*.16 + np.clip(-middle,0,.12)*.60)
    jaw_edge = zone(0,1.22,.70,.16)
    gain += value("jaw_define")*jaw_edge*middle*.95
    beard = value("beard_cast")*zone(0,1.02,.67,.32)*np.clip((.62-lum)*2.2,0,1)
    gain += .085*beard
    rosiness = value("skin_rosy")*.048 + value("blush")*.095*(zone(-.58,.42,.31,.23)+zone(.58,.42,.31,.23))
    warm = value("skin_warm")*.043
    result = image + face[:,:,None]*(gain[:,:,None] + np.stack(
        (-rosiness*.43-warm*np.ones_like(lum), -rosiness*.31, rosiness+warm), axis=-1))

    if value("moles"):
        # Inpaint only compact, dark spots; connected edges, eyes and facial hair are protected.
        local = cv2.medianBlur(np.uint8(np.clip(lum,0,1)*255), 9).astype(np.float32)/255
        dots = np.uint8((local-lum > .10) & (face > .8))
        count, components, stats, _ = cv2.connectedComponentsWithStats(dots)
        keep = np.zeros(count, np.uint8)
        for i in range(1, count):
            w, h, area = stats[i, 2:]
            keep[i] = 2 <= area <= 48 and max(w,h) < 11 and max(w,h) <= 2.5*min(w,h)
        dots = cv2.dilate(keep[components], np.ones((3,3),np.uint8)) * np.uint8(face>.75)
        if dots.any():
            fixed = cv2.inpaint(np.uint8(np.clip(image,0,1)*255),dots,3,cv2.INPAINT_TELEA).astype(np.float32)/255
            result += (fixed-image)*(dots*value("moles"))[:,:,None]

    eyes, lips = soft_label(labels,[4,5]), soft_label(labels,[12,13])
    # Separate existing whites and iris detail by local intensity; no artificial iris is painted.
    for idx in (4,5):
        m = soft_label(labels,[idx])
        values = lum[m>.45]
        if values.size < 5:
            continue
        lo, hi = np.percentile(values, [20,86])
        white = np.clip((lum-lo)/max(hi-lo,.08),0,1)**2
        white *= np.clip(1-(image.max(2)-image.min(2))/.55,0,1)
        amount = m*white*value("eye_white")
        result += amount[:,:,None]*(.60*(lum[:,:,None]-image)+.13*(1-lum[:,:,None]))
        result += (m*(1-white)*fine*value("eye_clarity")*1.8)[:,:,None]
        result += (m*np.clip((lum-max(.48,hi))/.20,0,1)*value("catchlight")*.21)[:,:,None]
    result += (eyes*value("eye_light")*(1-lum)*.13)[:,:,None]
    teeth = soft_label(labels,[11])*np.clip((lum-.26)/.38,0,1)*np.clip(1-(image[:,:,2]-image[:,:,1])/.32,0,1)
    result += teeth[:,:,None]*(value("teeth_white")*(lum[:,:,None]-image)*.9 +
                               value("teeth_light")*.23*(1-lum[:,:,None]))
    result += lips[:,:,None]*(value("lip_color")*(image-lum[:,:,None])*.85 +
                              np.clip(-fine,0,.08)[:,:,None]*value("lip_lines"))
    result -= (soft_label(labels,[2,3])*value("brow_depth")*lum*.30)[:,:,None]
    hair = soft_label(labels,[17])
    result += (hair*(np.maximum(middle,0)*value("hair_shine")*.95 + fine*value("hair_detail")*1.3))[:,:,None]

    # A smooth inverse warp, localized around the centre of each parsed feature.
    du = -.12*value("face_width")*u*zone(0,.42,1.12,.96)
    dv = (-.13*value("chin_len")*zone(0,1.25,.52,.31)
          + .13*value("double_chin")*zone(0,1.40,.70,.26))
    for ids, kind in [([4],"eye"),([5],"eye"),([2],"brow"),([3],"brow"),([10],"nose"),([11,12,13],"mouth")]:
        c = feature(labels,ids)
        if c is None:
            continue
        x, y = np.rint(c).astype(int)
        cu, cv = u[y,x], v[y,x]
        if kind == "eye":
            local = zone(cu,cv,.32,.23)
            du -= (.21*value("eye_size")*(u-cu)+np.sign(cu)*.07*value("eye_spacing"))*local
            dv -= .24*value("eye_size")*(v-cv)*local
        elif kind == "brow":
            dv += .10*value("brow_height")*zone(cu,cv,.40,.16)
        elif kind == "nose":
            local = zone(cu,cv,.34,.33)
            du -= .25*value("nose_width")*(u-cu)*local
            dv -= .10*value("nose_len")*local
        else:
            local = zone(cu,cv,.47,.18)
            du -= .24*value("mouth_width")*(u-cu)*local
            dv -= .34*value("lip_full")*(v-cv)*local
            dv += .09*value("smile")*(zone(cu-.30,cv,.16,.18)+zone(cu+.30,cv,.16,.18))
    field[:] = scale*(du[:,:,None]*axis + dv[:,:,None]*down)
    # A crop boundary must always meet the unedited photograph continuously.
    yy, xx = np.indices(labels.shape, np.float32)
    border = np.minimum(np.minimum(xx, yy), np.minimum(labels.shape[1]-1-xx, labels.shape[0]-1-yy))
    head = np.isin(labels, [1,2,3,4,5,6,7,8,9,10,11,12,13,14,17]).astype(np.uint8)
    distance = cv2.distanceTransform(1-head, cv2.DIST_L2, 3)
    support = np.exp(-(distance/max(2,scale*.12))**2)
    field *= (np.clip(border/(scale*.20),0,1)*support)[:,:,None]
    return result, field
