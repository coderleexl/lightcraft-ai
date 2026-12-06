"""Retouch an oriented LightCraft linear Rec.2020 source supplied by its render job."""
import hashlib
import json
import os
import tempfile
import sys
from pathlib import Path

import cv2
import numpy as np

from analysis import blend_maps, bounds, parse_faces
from worker import apply_roi
import body_tools

# Linear Rec.2020 and linear sRGB, D65. Preserve out-of-gamut colours and HDR
# headroom by adding only the retouch difference back to the original pixels.
TO_SRGB = np.array([[1.660491, -.587641, -.072850],
                    [-.124550, 1.132900, -.008349],
                    [-.018151, -.100579, 1.118730]], np.float32)
TO_2020 = np.linalg.inv(TO_SRGB)


def encode(linear):
    x = np.clip(linear @ TO_SRGB.T, 0, 1)
    x = np.where(x <= .0031308, x * 12.92, 1.055 * x ** (1 / 2.4) - .055)
    return np.rint(x[..., ::-1] * 65535).astype(np.uint16)


def decode(bgr):
    x = bgr[..., ::-1].astype(np.float32) / 65535
    return np.where(x <= .04045, x / 12.92, ((x + .055) / 1.055) ** 2.4)


def cached_arrays(kind, image, build, model_names):
    """32 replaceable slots per analysis type. Only masks and landmarks are retained."""
    signature = hashlib.sha256(image.tobytes())
    signature.update(str(image.shape).encode())
    for name in (*model_names, "native.py", "analysis.py", "body_tools.py"):
        info = Path(__file__).with_name(name).stat()
        signature.update(f"{info.st_size}:{info.st_mtime_ns}".encode())
    key = signature.hexdigest()
    folder = Path(tempfile.gettempdir()) / "LightCraft-portrait-analysis"
    folder.mkdir(exist_ok=True)
    slot = folder / f"{kind}-{int(key[:2],16)%32:02d}.npz"
    try:
        with np.load(slot,allow_pickle=False) as saved:
            if str(saved["key"]) == key:
                return {k:saved[k] for k in saved.files if k!="key"}
    except (OSError, ValueError, KeyError):
        pass
    arrays = build()
    with tempfile.NamedTemporaryFile(dir=folder,delete=False) as out:
        try:
            np.savez_compressed(out,key=key,**arrays)
            out.close()
            os.replace(out.name,slot)
        except PermissionError:
            # A different worker may be reading this slot on Windows.
            pass
        finally:
            out.close()
            Path(out.name).unlink(missing_ok=True)
    return arrays


def apply_body(image, proxy_bgr, recipe, path, face_settings):
    h,w = image.shape[:2]
    ph,pw = proxy_bgr.shape[:2]
    def detect_pose():
        detected = body_tools.detect(proxy_bgr)
        return dict(points=np.array([p for p,_ in detected],np.float32),
                    masks=np.array([np.rint(m*255) for _,m in detected],np.uint8))
    poses = cached_arrays("pose",proxy_bgr,detect_pose,["pose_landmarker_lite.task"])
    people = [(p,m.astype(np.float32)/255) for p,m in zip(poses["points"],poses["masks"])]
    if not people:
        return 0
    field, delta = body_tools.corrections(proxy_bgr, people, recipe, face_settings)
    if not np.any(field) and not np.any(delta):
        return len(people)
    # Convert only a colour difference; resample shapes in the full-range linear source.
    before = proxy_bgr.astype(np.uint16)*257
    after = np.uint16(np.rint(np.clip(proxy_bgr.astype(np.float32)/255+delta,0,1)*65535))
    change = ((decode(after)-decode(before)) @ TO_2020.T).astype(np.float32)
    shifted = np.memmap(path.with_suffix(".pose.rgb"), dtype="<f4", mode="w+", shape=image.shape)
    x = np.arange(w, dtype=np.float32)[None,:]
    for row in range(0,h,160):
        y = np.arange(row,min(row+160,h),dtype=np.float32)[:,None]
        xx,yy = np.broadcast_arrays((x+.5)*pw/w-.5, (y+.5)*ph/h-.5)
        displacement = cv2.remap(field,xx,yy,cv2.INTER_LINEAR,borderMode=cv2.BORDER_REPLICATE)
        sx,sy = x+displacement[:,:,0]*w/pw, y+displacement[:,:,1]*h/ph
        original = cv2.remap(image,sx,sy,cv2.INTER_LINEAR,borderMode=cv2.BORDER_REPLICATE)
        color = cv2.remap(change,(sx+.5)*pw/w-.5,(sy+.5)*ph/h-.5,cv2.INTER_LINEAR,borderMode=cv2.BORDER_REPLICATE)
        shifted[row:row+len(y)] = original+color
    for row in range(0,h,160):
        image[row:row+160] = shifted[row:row+160]
    return len(people)


def match_subjects(faces, people):
    points = faces["points"].tolist()
    matched = {}
    used = set()
    distances = []
    for index, point in enumerate(points):
        box = faces["boxes"][index]
        radius = min(600, max(90, min(box[2]-box[0], box[3]-box[1])*1800))
        for other, subject in enumerate(people):
            distance = np.linalg.norm(np.float32(point)-subject["point"])
            if distance < radius:
                distances.append((distance,index,other))
    for _,index,other in sorted(distances):
        if index not in matched and other not in used:
            matched[index] = people[other]["values"]
            points[index] = people[other]["point"]
            used.add(other)
    return points, matched


def run(path, width, height, recipe, overlay, scan=False):
    image = np.memmap(path, dtype="<f4", mode="r+", shape=(height, width, 3))
    scale = min(1200 / max(width, height), 3.)
    size = (max(1, round(width * scale)), max(1, round(height * scale)))
    proxy = path.with_suffix(".png")
    small = cv2.resize(image, size, interpolation=cv2.INTER_AREA if scale < 1 else cv2.INTER_LINEAR)
    proxy_bgr = (encode(small) >> 8).astype(np.uint8)
    ok, data = cv2.imencode(".png", proxy_bgr)
    if not ok:
        raise ValueError("Could not encode the portrait analysis image")
    data.tofile(proxy)
    faces = cached_arrays("faces",proxy_bgr,lambda:parse_faces(proxy),["yunet.onnx","parsing.onnx"])
    boxes = faces["boxes"]
    points, matched = match_subjects(faces, recipe.get("people", []))
    if scan:
        return dict(faces=len(points), points=sorted(points), bodies=None, delta_before=None, delta_after=None)
    body_requested = body_tools.requested(recipe)
    if not len(boxes) and not body_requested:
        if max(width, height) <= 320:
            return dict(faces=0, delta_before=None, delta_after=None)
        raise ValueError("No faces suitable for retouching were detected.")
    blends = [None] * len(boxes)
    if len(boxes) and (recipe["smooth"] or any(v.get("smooth",0) for v in matched.values())):
        blends = cached_arrays("texture",proxy_bgr,lambda:blend_maps(proxy,boxes),
                              ["yunet.onnx","parsing.onnx","retouch_generator.onnx"])["maps"]
    deltas = []
    for index,(box, labels, blend) in enumerate(zip(boxes, faces["labels"], blends)):
        local = {**recipe, **matched.get(index,{})}
        modifiers = {"pores","beard_guard","makeup_guard","people",*body_tools.BODY_KEYS}
        if not overlay and not any(value for key,value in local.items() if key not in modifiers):
            continue
        left, top, right, bottom = bounds(box, image.shape)
        if left >= right or top >= bottom:
            continue
        roi = image[top:bottom, left:right]
        # Bound the temporary float colour planes for full-resolution exports.
        before = np.empty(roi.shape, np.uint16)
        for start in range(0, len(roi), 256):
            rows = slice(start, start + 256)
            before[rows] = encode(roi[rows])
        after, initial, final = apply_roi(before, labels, blend, local, overlay)
        if initial is not None:
            deltas.append((initial, final))
        for start in range(0, len(roi), 256):
            rows = slice(start, start + 256)
            change = decode(after[rows]) - decode(before[rows])
            roi[rows] += change @ TO_2020.T
    bodies = None
    if body_requested:
        body_scale = min(1., 720/max(proxy_bgr.shape[:2]))
        body_proxy = cv2.resize(proxy_bgr,None,fx=body_scale,fy=body_scale,interpolation=cv2.INTER_AREA) if body_scale<1 else proxy_bgr
        face_settings = [(np.float32(p)/10000, float(max(b[2]-b[0],b[3]-b[1])),matched.get(i,{})) for i,(p,b) in enumerate(zip(faces["points"],boxes))]
        bodies = apply_body(image, body_proxy, recipe, path, face_settings)
    image.flush()
    means = np.mean(deltas, axis=0).tolist() if deltas else (None, None)
    return dict(faces=len(boxes), points=sorted(points), bodies=bodies, delta_before=means[0], delta_after=means[1])


if __name__ == "__main__":
    try:
        report = run(Path(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3]),
            json.loads(sys.argv[4] if sys.argv[4].lstrip().startswith("{") else Path(sys.argv[4]).read_text(encoding="utf8")),
            sys.argv[5] == "mask", sys.argv[5] == "scan")
        print(json.dumps(report))
    except Exception as error:
        print(error, file=sys.stderr)
        sys.exit(1)
