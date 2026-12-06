# Studio 使用的第三方组件

自有代码采用仓库根目录的 MIT 或 Apache-2.0 许可证。以下模型由安装程序从各自的发布位置下载，模型权重和转换工具均未纳入仓库。模型、训练数据和源码的授权应分别查看。

| 内容 | 来源与用途 |
|---|---|
| LightCraft 0.22.0 | [storytold/lightcraft](https://github.com/storytold/lightcraft/releases/tag/v0.22.0)，ArtCraft Team 与贡献者。原生显影引擎，保留根目录 NOTICE、LICENSE-MIT、LICENSE-APACHE。 |
| YuNet | [OpenCV Zoo / YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet)。本地检测人脸并定位裁剪区域。 |
| BiSeNet ResNet18 v2 | [yakhyo/face-parsing](https://github.com/yakhyo/face-parsing)，基于 CelebAMask-HQ 的人脸解析。使用独立的脸、颈和五官类别。 |
| ABPN | [Lei 等，ABPN / CRHD-3K](https://github.com/youngLBW/CRHD-3K) 与 [Alibaba ModelScope 模型](https://modelscope.cn/models/damo/cv_unet_skin_retouching_torch/summary)。安装器使用 [aoguai 的部署项目](https://github.com/aoguai/skin-retouching-onnxruntime/tree/36bf4aa9b334957806b65f8eaf7a319aedd45dd3) 提供的权重镜像与转换脚本。 |
| MediaPipe Pose Landmarker Lite | [Google AI Edge](https://ai.google.dev/edge/mediapipe/solutions/vision/pose_landmarker)，用于本机人体关键点和分割蒙版。安装器校验 Google 发布的模型文件。 |
| 推理与图像处理 | [ONNX Runtime](https://github.com/microsoft/onnxruntime)（MIT）、[OpenCV](https://github.com/opencv/opencv)（Apache-2.0）、[NumPy](https://github.com/numpy/numpy)（BSD-3-Clause）。转换工具使用 PyTorch 和 ONNX，依赖包保留各自附带的通知。 |

本机验收使用 NASA 的 Eileen Collins 宇航员照片，样片副本来自 [scikit-image 测试数据](https://scikit-image.org/docs/stable/api/skimage.data.html#skimage.data.astronaut)，未随工作台分发。
