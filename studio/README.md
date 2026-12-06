# LightCraft 人像工具

当前入口是仓库根目录下的 `target\debug\lightcraft.exe`。在 Windows 运行本目录的 `setup.ps1` 构建原版应用并安装人像模型。在原有工具栏选择「人像」即可调整当前照片。预览与常规导出共用人像处理，编辑保存在原图库。

从仓库根目录运行以下命令。构建使用 Windows x64、Python 3.13、Rust MSVC 工具链和 Visual C++ 构建工具。

```powershell
.\studio\setup.ps1
.\target\debug\lightcraft.exe
```

在「人像」中点「检测人物」，可按画面从左到右选择单人。给人物指定分组后，点对应分组即可一起调整。每个分组右侧的「重置」只重置该组参数。皮肤质感、肤色色板和脸型预设都能继续微调。全身美形通过本地 MediaPipe 关键点和人物蒙版定位，手脚或关节被遮挡时，相应区域可能没有变化。

原版面板位于 `crates/ui-egui/src/panels/right/portrait.rs`，显影参数位于 `crates/develop/src/portrait.rs`。本地像素处理及回归测试位于 `studio/plugins/portrait-worker`。在模型环境中运行 `test_retouch.py` 可验证眼部蒙版、人体形变范围和多人定位。

## 早期独立原型（历史代码）

Windows 本地摄影工作台。Rust / egui 管理图库、异步预览和参数，固定版本的 LightCraft CLI 负责 RAW 解码与显影。人像插件通过独立的 Python 进程运行 ONNX 模型。模型安装完成后，修图可离线使用。

### 运行早期原型

需要 x64 Windows、64 位 Python 3.13（命令为 `python`）、稳定版 Rust MSVC 工具链和 Visual C++ 构建工具。在本目录运行：

```powershell
cargo build --manifest-path Cargo.toml
.\target\debug\lightcraft-ai.exe
```

首次安装会下载并校验 LightCraft 0.22.0 便携版、YuNet、BiSeNet 和 ABPN 权重，创建运行环境，并使用独立的 PyTorch 构建环境将 ABPN 权重转为 ONNX。安装文件在 `%LOCALAPPDATA%\LightCraft-AI`。后续启动直接打开 exe。仓库只分发工作台源码，模型分别适用其发布者的使用条件。

### 早期原型的选片与人像精修

1. 导入照片或拖入文件夹（读取当前层）。在“低锐度待复核”中调整阈值。P / X / U 分别标记精选、废片或清除标记，随后自动前进。
2. 双击照片或按 D 进入精修暗房。肤色面板提供脸颈肤色统一、通透度、冷白／暖粉和杂色控制。打开蒙版，绿色表示脸部皮肤，蓝色表示颈部皮肤；同时识别到两块皮肤时显示处理前后的 OKLab 色差（×100）。
3. 质感面板提供 ABPN 磨皮、毛孔保留（默认 95%）、点状瑕疵和泪沟／法令纹、颈纹的局部修饰。点状瑕疵与纹路工具使用局部图像统计，磨皮使用神经网络。
4. 脸型面板支持脸型流畅、太阳穴、颧弓、下颌四项微调。当前算法根据皮肤与五官分割轮廓生成局部位移场，适合正面或轻度侧脸。106 点人脸网格、全身 ARAP 塑形、手臂与锁骨肤色统一、按人选择、同组同步仍待开发。
5. 按住反斜杠查看零调整原片。曝光与人像参数按照片保存在本机图库。点击“导出副本”生成全尺寸 JPEG 或 16 位 TIFF。皮肤蒙版只用于预览。人像处理路径按 sRGB 处理像素，当前导出不会完整保留 EXIF / ICC 元数据。

同一张照片检出的所有脸共用当前参数。没有检测到可用人脸时会给出错误提示。会话内复用中性预览、分割结果和磨皮混合图。图库位于 `%LOCALAPPDATA%\LightCraft-AI\studio\catalog.json`，测试可通过 `LIGHTCRAFT_STUDIO_DATA` 使用独立目录。

### 早期原型的代码与测试

| 位置 | 职责 |
|---|---|
| `apps/desktop` | egui 界面、任务队列与预览缓存 |
| `crates/plugin-api` | 平台接口、显影接口、人像参数与诊断结果 |
| `domains/catalog_culling` | 图库保存、非破坏编辑、导出防覆盖 |
| `domains/portrait_studio` | 组合显影和人像处理，管理会话缓存 |
| `plugins/lightcraft-cli`、`platforms/windows` | 上游引擎适配与 Windows 运行环境 |
| `plugins/portrait-worker` | 本机人脸检测、语义分割、调色、磨皮与局部形变 |

运行 `cargo test --workspace --locked`。安装完成后，设置 `LIGHTCRAFT_CLI` 为便携版引擎的绝对路径，运行 `cargo test -p lightcraft-cli-plugin --test engine -- --ignored`。人像集成测试另外需要一张正面、露出颈部的本机测试照片，将 `LIGHTCRAFT_PORTRAIT_FIXTURE` 指向它，然后执行 `cargo test -p portrait-studio --test portrait -- --ignored`。

工作台自有代码沿用仓库根目录的 MIT 或 Apache-2.0 双许可证。第三方软件与模型来源见 [ATTRIBUTION.md](ATTRIBUTION.md)。
