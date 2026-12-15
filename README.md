# FlyClip

本分支的默认入口为根目录 `App.tsx`，使用 NSH 0.9.0 和 Rust。安装 NSH 与 Rust 后，在仓库根目录运行 `nsh run` 启动热重载。运行 `nsh check` 检查工程，`nsh package --target windows` 生成 Windows 发行包，输出目录为 `.nsh/out/`。

界面位于 `src/ui/`，原生桥接模块位于 `ext/flyclip-native/`，共享 Rust 逻辑位于 `crates/flyclip-runtime/`。应用配置、测试和已知限制见 [NSH 说明](docs/NSH.md)。

## 原 GPUI 版本与共享核心

Windows 上的 PopClip：在任意程序里选中文本，光标附近浮出一条动作栏，点击执行动作。
动作由扩展提供，扩展应当几分钟就能手写一个。

Rust + [Slint](https://slint.dev)，单文件 9 MB，常驻托盘。

> **状态：早期开发中。** 主链路已经跑通——划词、动作栏、内置动作、托盘、设置持久化都能用，
> 但图标、结果窗、脚本宿主、扩展导入都还没做。详见 [`docs/ROADMAP.md`](docs/ROADMAP.md)。

## 三条不可妥协的原则

1. **绝不抢焦点。** 动作栏一旦激活，源程序的选区就没了，依赖选区的动作全部失效。
2. **绝不打扰。** 没选中文本时不出现；全屏游戏、演示模式下彻底静默；用户自己在复制粘贴时让路。
3. **绝不破坏。** 剪贴板兜底必须完整还原用户原有内容——包括图片、RTF、自定义格式。

## GPUI 版构建与运行

需要 Rust 1.92+。

```powershell
scripts\release-run.bat     # 构建 release 并启动（要试用就点这个）
scripts\release.bat         # 只构建，产物在 dist\
scripts\dev.bat             # 调试版，带控制台看日志
```

启动后**没有窗口**，去托盘找图标。设置在 `%APPDATA%\flyclip\settings.json`，
日志在 `%APPDATA%\flyclip\flyclip.log`。

命令行等价：`cargo run -p flyclip`。

## 现在能用的

- **选区捕获**：UI Automation（含坐标）→ 鼠标下的元素 → OLE 剪贴板兜底
- **触发**：拖拽、双击、三击、Shift+点击；关掉自动划词即被动模式，按热键取词
- **排除规则**：应用与网站黑名单、域名与路径通配符、白名单例外（`!`）、正则匹配、进程选择器
- **动作栏**：不抢焦点、多显示器、跨 DPI 定位
- **扩展模型**：YAML / JSON 配置（弃用旧版 plist，提供在线迁移转换工具），requirements 收窄、regex 匹配、before/after 步骤
- **内置动作**：复制 / 剪切 / 粘贴 / 打开链接 / 发邮件 / 大小写转换 / trim
- **系统集成**：托盘、单实例、开机自启、全局热键、配置持久化

PopClip 官方语料中 **86 个现代配置（YAML/JSON）全部解析并编译通过**（131 个旧版 plist 扩展已提供一键转 YAML 工具）：

```
cargo run -p flyclip-ext --example corpus
```

## 还没做的

图标 DSL、结果窗、PowerShell 与 JS 脚本宿主、扩展启用/停用与导入、
MSAA 捕获层、打包与签名。

提权窗口（任务管理器、注册表编辑器）读不到选区，这条至今无解——
要么整体提权，要么走 `uiAccess`（需签名并装进 Program Files）。

## 文档导航

### 📋 产品策划与路线规划
- [`docs/REQUIREMENTS.md`](docs/REQUIREMENTS.md) —— **产品需求与行为定义**：核心场景、三条不可妥协原则、选区捕获与动作条窗口行为
- [`docs/ROADMAP.md`](docs/ROADMAP.md) —— **开发计划与进度路线图**：里程碑规划（M0-M7）、各阶段技术债务与实机踩坑记录

### 📐 核心架构与技术规范
- [`docs/POPUP_LOGIC.md`](docs/POPUP_LOGIC.md) —— **选区捕获与弹出逻辑设计**：鼠标手势状态机、UIA 四阶抓词流水线、智能可编辑性探测
- [`docs/RULES.md`](docs/RULES.md) —— **排除规则系统规范**：应用排除、网站通配符、白名单机制、多浏览器 UIA 捕获架构与基准压测
- [`docs/EXTENSIONS.md`](docs/EXTENSIONS.md) —— **扩展规范与开发指南**：PopClip 兼容模型、内嵌 JS 引擎、跨平台调用 CLI / 本地服务、WebDAV 多端同步
- [`docs/GPUI_UI_GUIDELINES.md`](docs/GPUI_UI_GUIDELINES.md) —— **GPUI 界面开发规范**：异步文件对话框、焦点管理、Theme Token 色彩与交互原则

### 🛠️ 工具与工程维护
- [`docs/TOOLS.md`](docs/TOOLS.md) —— **工具与工程维护总览**：构建发布脚本、打包器、性能画像探针与数据同步工具
- [`docs/ICONS.md`](docs/ICONS.md) —— **图标设计与图标库规范**：24×24 视口标准、45+ 内置精选图标库与 5 步新增图标流程

## 诊断与维护工具

```powershell
scripts\dev.bat -Example clipprobe   # 剪贴板被谁占着、占多久
scripts\dev.bat -Example spike       # 手动划词，看捕获链每一层的结果
scripts\dev.bat -Example hooktest    # 底层全局鼠标钩子自检
scripts\dev.bat -Example corpus      # 跑 PopClip 扩展语料库批量解析
python scripts\update_tld.py         # 自动从 IANA 同步最新 TLD 顶级域名库
```

## 致谢与许可

GPL-3.0，见 [LICENSE](LICENSE)。

选区捕获逻辑移植自 [selection-hook](https://github.com/0xfullex/selection-hook)（MIT）——
手势阈值、回退顺序、各家程序的行为绕行都是它作者趟出来的，见 [NOTICE](NOTICE)。

扩展模型的语义几乎全盘沿用 [PopClip](https://www.popclip.app)，那套东西经过了 217 个扩展的验证。
