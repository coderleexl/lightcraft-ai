"""Pose-local image warps and skin corrections. All distances are in upright image pixels."""
from pathlib import Path

import cv2
import numpy as np


BODY_KEYS = ("body_slim", "shoulder_width", "waist", "hip_width", "arm_slim",
             "thigh_slim", "calf_slim", "leg_length", "body_skin", "body_spots",
             "body_light", "hand_skin", "hand_light", "foot_skin", "foot_light")


def requested(recipe):
    return any(recipe.get(key, 0) for key in BODY_KEYS) or any(
        any(p.get("values", {}).get(key, 0) for key in BODY_KEYS) for p in recipe.get("people", []))


def detect(bgr):
    import mediapipe as mp
    from mediapipe.tasks.python import BaseOptions, vision
    model = Path(__file__).with_name("pose_landmarker_lite.task")
    options = vision.PoseLandmarkerOptions(
        base_options=BaseOptions(model_asset_buffer=model.read_bytes()),
        num_poses=6, min_pose_detection_confidence=.45, min_pose_presence_confidence=.45,
        output_segmentation_masks=True)
    rgb = cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
    with vision.PoseLandmarker.create_from_options(options) as tracker:
        result = tracker.detect(mp.Image(image_format=mp.ImageFormat.SRGB, data=rgb))
        people = []
        for pose, mask in zip(result.pose_landmarks, result.segmentation_masks or []):
            points = np.float32([[p.x*rgb.shape[1], p.y*rgb.shape[0],
                                  min(p.visibility, p.presence)] for p in pose])
            people.append((points, mask.numpy_view().squeeze().copy()))
        return people


def corrections(bgr, people, recipe, face_settings=()):
    """Return inverse warp in proxy pixels and additive BGR colour difference in [−1, 1]."""
    h, w = bgr.shape[:2]
    yy, xx = np.indices((h,w), np.float32)
    field = np.zeros((h,w,2), np.float32)
    color = np.zeros((h,w,3), np.float32)
    img = bgr.astype(np.float32)/255
    blurred = cv2.bilateralFilter(img, 7, .065, 4)
    median = cv2.medianBlur(bgr, 5).astype(np.float32)/255
    crcb = cv2.cvtColor(bgr, cv2.COLOR_BGR2YCrCb).astype(np.float32)
    # Soft chroma limits keep clothes, grass and hair out of skin adjustments.
    ramp = lambda values: np.clip(values,0,1)
    skin = (ramp((crcb[:,:,1]-126)/13)*ramp((185-crcb[:,:,1])/12)*
            ramp((crcb[:,:,2]-70)/14)*ramp((139-crcb[:,:,2])/13))
    # Associate each skeleton with at most one detected face. Unmatched bodies keep the global settings.
    assignments = {}
    used = set()
    distances = []
    for index, (pts, _) in enumerate(people):
        for other, (centre, face_span, overrides) in enumerate(face_settings):
            nose = pts[0,:2] / np.float32([w,h])
            distance = float(np.linalg.norm((nose-centre)*np.float32([w,h])))
            if pts[0,2]>.40 and distance < max(8., face_span*max(w,h)*.45):
                distances.append((distance,index,other))
    for _, index, other in sorted(distances):
        if index not in assignments and other not in used:
            used.add(other)
            assignments[index] = face_settings[other][2]
    for index, (pts, person) in enumerate(people):
        effective = {**recipe, **assignments.get(index,{})}
        strength = lambda key: effective.get(key, 0) / 100
        seen = lambda i: pts[i,2] >= .45 and 0 <= pts[i,0] < w and 0 <= pts[i,1] < h
        if not seen(11) or not seen(12):
            continue
        q = pts[:,:2]
        shoulders = (q[11]+q[12])*.5
        span = max(float(np.linalg.norm(q[11]-q[12])),12.)
        horiz = (q[12]-q[11])/span
        vertical = np.float32([-horiz[1],horiz[0]])
        if vertical[1]<0:
            vertical *= -1
        across = (xx-shoulders[0])*horiz[0]+(yy-shoulders[1])*horiz[1]
        along = (xx-shoulders[0])*vertical[0]+(yy-shoulders[1])*vertical[1]
        def spot(point, radius):
            return np.exp(-((xx-point[0])**2+(yy-point[1])**2)/max(radius**2,1))
        in_person = ramp((person-.15)/.7)
        # Taper into a narrow surrounding band; a discontinuous warp at the silhouette leaves a double edge.
        dist = cv2.distanceTransform(np.uint8(person<.5),cv2.DIST_L2,3)
        edge = np.exp(-(dist/max(3,span*.09))**2)
        offset = np.zeros_like(field)
        def squeeze(i, j, radius, amount):
            if not amount or not seen(i) or not seen(j):
                return
            line = q[j]-q[i]
            length = float(np.linalg.norm(line))
            if length < 3:
                return
            direction = line/length
            normal = np.float32([-direction[1],direction[0]])
            proj = (xx-q[i,0])*direction[0]+(yy-q[i,1])*direction[1]
            signed = (xx-q[i,0])*normal[0]+(yy-q[i,1])*normal[1]
            envelope = np.exp(-(signed/radius)**2-((proj-.5*length)/(.58*length))**4)
            offset[:] += (amount*signed*envelope)[:,:,None]*normal

        has_hips = seen(23) and seen(24)
        if has_hips:
            hips = (q[23]+q[24])*.5
            torso = max(span*.55, float(np.dot(hips-shoulders,vertical)))
            mid = shoulders + .64*(hips-shoulders)
            u = across/span
            v = along/torso
            torso_mask = np.exp(-(u/.64)**4-((v-.52)/.64)**4)
            waist_line = (xx-mid[0])*horiz[0]+(yy-mid[1])*horiz[1]
            hip_line = (xx-hips[0])*horiz[0]+(yy-hips[1])*horiz[1]
            lateral = (.16*strength("body_slim")*across*torso_mask +
                       .22*strength("waist")*waist_line*np.exp(-(waist_line/(.55*span))**4-((v-.65)/.24)**2) -
                       .17*strength("hip_width")*hip_line*np.exp(-(hip_line/(.61*span))**4-((v-1)/.27)**2))
            offset += lateral[:,:,None]*horiz
            if (seen(27) or seen(28)) and strength("leg_length"):
                height = max([float(np.dot(q[i]-hips,vertical)) for i in (27,28) if seen(i)])
                if height > span*.4:
                    envelope = np.exp(-((along-torso)/max(height*.65,1))**2-(hip_line/(span*.85))**4)
                    taper = ramp((torso+height-along)/max(height*.35,1))
                    offset += (.065*height*strength("leg_length")*envelope*taper)[:,:,None]*vertical
        shoulder_zone = np.exp(-(across/(span*.72))**4-(along/(span*.30))**2)
        offset -= (.15*strength("shoulder_width")*across*shoulder_zone)[:,:,None]*horiz
        hands = np.zeros((h,w), np.float32)
        feet = np.zeros_like(hands)
        for side in (0,1):
            squeeze(11+side,13+side,span*.22,.23*strength("arm_slim"))
            squeeze(13+side,15+side,span*.17,.18*strength("arm_slim"))
            squeeze(23+side,25+side,span*.29,.26*strength("thigh_slim")+.09*strength("body_slim"))
            squeeze(25+side,27+side,span*.22,.25*strength("calf_slim")+.08*strength("body_slim"))
            if seen(15+side) and seen(19+side):
                hands = np.maximum(hands,spot((q[15+side]+q[19+side])*.5,span*.16))
            if seen(27+side) and seen(31+side):
                feet = np.maximum(feet,spot((q[27+side]+q[31+side])*.5,span*.21))
        field += offset*edge[:,:,None]
        visible_skin = skin*in_person
        body = ramp((along+span*.09)/(span*.15))*visible_skin
        hands *= visible_skin
        feet *= visible_skin
        smooth = body*strength("body_skin") + hands*strength("hand_skin") + feet*strength("foot_skin")
        brighten = body*strength("body_light") + hands*strength("hand_light") + feet*strength("foot_light")
        color += (blurred-img)*ramp(smooth)[:,:,None]*.87 + (1-img)*ramp(brighten)[:,:,None]*.13
        dark = np.maximum(median.mean(2)-img.mean(2),0)
        color += (median-img)*(ramp((dark-.022)/.06)*body*strength("body_spots"))[:,:,None]
    # Pin the image boundary so a body at an edge cannot reveal a replicated border.
    edge_dist = np.minimum(np.minimum(xx, yy), np.minimum(w-1-xx, h-1-yy))
    field *= np.clip(edge_dist/max(4.,min(h,w)*.018),0,1)[:,:,None]
    return field, color
