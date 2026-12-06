"""Deterministic pixel tests for retouch masks and warps, without model downloads."""
import unittest

import cv2
import numpy as np

from body_tools import corrections
from face_tools import face_edits
from native import match_subjects


class RetouchTests(unittest.TestCase):
    def test_eye_light_is_limited_to_the_parsed_eyes(self):
        labels = np.zeros((128, 128), np.uint8)
        cv2.ellipse(labels, (64, 60), (36, 46), 0, 0, 360, 1, -1)
        for x, label in [(50, 4), (78, 5)]:
            cv2.ellipse(labels, (x, 48), (6, 3), 0, 0, 360, label, -1)
        image = np.full((128, 128, 3), .45, np.float32)
        skin = np.float32(labels == 1)
        edited, warp = face_edits(image, labels, {"eye_light": 75}, skin)
        eyes = np.isin(labels, [4, 5])
        np.testing.assert_array_equal(image[~eyes], edited[~eyes])
        self.assertGreater(float(np.mean(edited[eyes]-image[eyes])), .03)
        self.assertFalse(warp.any())

    def test_pose_warp_requires_visible_joints_and_pins_the_background(self):
        pts = np.zeros((33, 3), np.float32)
        for i, (x, y) in {11:(48,30), 12:(80,30), 23:(50,72), 24:(78,72),
                          25:(51,92), 26:(78,92), 27:(52,117), 28:(77,117)}.items():
            pts[i] = [x, y, 1]
        mask = np.zeros((128, 128), np.float32)
        mask[23:121, 40:88] = 1
        image = np.full((128, 128, 3), 120, np.uint8)
        field, color = corrections(image, [(pts,mask)], {"waist":75, "leg_length":50})
        self.assertGreater(float(abs(field).max()), 1)
        self.assertLess(float(abs(field[:, :15]).max()), .001)
        self.assertFalse(color.any())
        pts[[27,28],2] = 0
        field, _ = corrections(image, [(pts,mask)], {"leg_length":75})
        self.assertFalse(field.any())

    def test_subject_edits_follow_position_when_detection_order_changes(self):
        faces = {"points":np.array([[7020,3000],[1990,3010]]),
                 "boxes":np.array([[.56,.17,.85,.48],[.07,.16,.35,.47]])}
        people = [{"point":[2000,3000],"values":{"eye_light":40}}]
        points, overrides = match_subjects(faces, people)
        self.assertEqual(points, [[7020,3000],[2000,3000]])
        self.assertEqual(overrides, {1:{"eye_light":40}})


if __name__ == "__main__":
    unittest.main()
