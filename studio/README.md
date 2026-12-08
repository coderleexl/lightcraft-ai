# LightCraft 人像工具

当前入口是仓库根目录下的 `target\debug\lightcraft.exe`。在 Windows 运行本目录的 `setup.ps1` 构建原版应用并安装人像模型。在原有工具栏选择「人像」即可调整当前照片。预览与常规导出共用人像处理，编辑保存在原图库。

从仓库根目录运行以下命令。构建使用 Windows x64、Python 3.13、Rust MSVC 工具链和 Visual C++ 构建工具。

```powershell
.\studio\setup.ps1
.\target\debug\lightcraft.exe
```

在「人像」中点「检测人物」，可按画面从左到右选择单人。给人物指定分组后，点对应分组即可一起调整。每个分组右侧的「重置」只重置该组参数。皮肤质感、肤色色板和脸型预设都能继续微调。全身美形通过本地 MediaPipe 关键点和人物蒙版定位，手脚或关节被遮挡时，相应区域可能没有变化。

原版面板位于 `crates/ui-egui/src/panels/right/portrait.rs`，显影参数位于 `crates/develop/src/portrait.rs`。本地像素处理及回归测试位于 `studio/plugins/portrait-worker`。在模型环境中运行 `test_retouch.py` 可验证眼部蒙版、人体形变范围和多人定位。

## 本地人像运行环境

`studio` 目录保存集成版的人像安装脚本和 Python 处理引擎。早期独立工作台及其 Cargo workspace 已移除，旧代码可在 Git 历史中查看。

模型和 Python 环境安装在 `%LOCALAPPDATA%\LightCraft-AI\portrait`。安装器下载并校验 YuNet、BiSeNet、ABPN 和 MediaPipe 姿态模型，并使用单独的 PyTorch 构建环境将 ABPN 权重转换为 ONNX。模型安装完成后，人像处理可离线使用。

Rust 主程序通过 `crates/engine/src/portrait.rs` 按需启动 `native.py`，传入图片和调整参数，再读取处理结果；`worker.py` 提供它所需的共享处理函数。它们都是后台处理代码，无需启动另一个工作台。

## 回归检查

集成版的参数、撤销和重置测试位于 `crates/engine/tests/it/portrait.rs`。从仓库根目录运行：

```powershell
cargo test --locked -p lightcraft-engine --test it portrait::
```

像素处理测试不需要下载模型。安装 Python 依赖后，从仓库根目录运行：

```powershell
& "$env:LOCALAPPDATA\LightCraft-AI\portrait\venv\Scripts\python.exe" .\studio\plugins\portrait-worker\test_retouch.py
```

自有代码沿用仓库根目录的 MIT 或 Apache-2.0 双许可证。第三方软件与模型来源见 [ATTRIBUTION.md](ATTRIBUTION.md)。
