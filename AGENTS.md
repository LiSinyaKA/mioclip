# FlyClip AI Agent 指南 (AGENTS.md)

本文档是 **FlyClip** 代码库的结构大纲、规范索引与核心守则，供 AI 助手（Antigravity, Cursor, Copilot 等）快速查阅。

---

## 1. 模块结构索引

| Crate / 目录 | 职责与定位 | 关键文件 |
| :--- | :--- | :--- |
| **`crates/flyclip`** | 程序入口、选区抓词状态机、系统托盘、热键、配置持久化 | [`src/app.rs`](crates/flyclip/src/app.rs), [`src/settings.rs`](crates/flyclip/src/settings.rs) |
| **`crates/flyclip-ui`** | GPUI 界面（Action Bar、设置面板）、主题系统、内置图标库、i18n | [`src/bar_view.rs`](crates/flyclip-ui/src/bar_view.rs), [`src/settings_view.rs`](crates/flyclip-ui/src/settings_view.rs) |
| **`crates/flyclip-ext`** | PopClip 扩展清单解析、Matcher 匹配引擎、动作编译器 | [`src/matching.rs`](crates/flyclip-ext/src/matching.rs), [`src/runtime.rs`](crates/flyclip-ext/src/runtime.rs) |
| **`crates/flyclip-exec`** | 扩展执行引擎（Node.js, Python, PowerShell, Shell, URL 模板） | [`src/lib.rs`](crates/flyclip-exec/src/lib.rs) |
| **`crates/flyclip-core`** | 基础模型、URL 规则双遍匹配、进程检测与字符串工具 | [`src/url_rules.rs`](crates/flyclip-core/src/url_rules.rs) |
| **`docs/`** | 架构设计、交互规范、图标标准与规则文档目录 | 详见下方文档索引 |

---

## 2. 核心架构与技术规范

开发相关功能前，**必须优先阅读** 对应领域的规范文档：

- 🎯 **选区捕获与弹出机制设计**：[`docs/POPUP_LOGIC.md`](docs/POPUP_LOGIC.md)
  - 鼠标手势状态机、UIA 四阶抓词流水线、智能可编辑性探测、避让与翻转布局算法。
- 🖥️ **GPUI 界面与交互指南**：[`docs/GPUI_UI_GUIDELINES.md`](docs/GPUI_UI_GUIDELINES.md)
  - Theme Token 色彩、深浅色模式切换、卡片间距、120 FPS 性能规范。
- 🧩 **扩展系统规范**：[`docs/EXTENSIONS.md`](docs/EXTENSIONS.md)
  - PopClip 兼容模型、Extension Manifest 字段、脚本与选项定义。
- 🚫 **应用与网址排除规则系统**：[`docs/RULES.md`](docs/RULES.md)
  - 进程通配符、多层级 URL 规则（`!` 白名单、`*`、`regex:`）、600ms TTL LRU 缓存。

---

## 3. 产品策划与需求规划

产品定义、业务需求、功能范围与演进节奏：

- 📋 **产品需求与行为定义**：[`docs/REQUIREMENTS.md`](docs/REQUIREMENTS.md)
  - 核心场景、三条不可妥协原则（不抢焦点/不打扰/不破坏）、动作条窗口交互行为。
- 🗺️ **功能路线图与开发进度**：[`docs/ROADMAP.md`](docs/ROADMAP.md)
  - 里程碑（M0-M7）、各阶段技术债务与实机踩坑/验证记录。

---

## 4. 工具与工程维护指南

项目维护、构建发布、诊断调试与数据同步：

- 🛠️ **工具与工程维护总览**：[`docs/TOOLS.md`](docs/TOOLS.md)
  - 构建发布脚本（Release / Dev / Inno Setup / Portable）、性能画像与诊断测试。
- 🎨 **图标设计与图标库规范**：[`docs/ICONS.md`](docs/ICONS.md)
  - 24×24 视口、2px stroke、`round/round` 端点、`fill="none"`（Lucide / Tabler 规范）；
  - 45+ 内置图标库目录与 5 步新增图标流程。
- 🔬 **诊断探针与测试工具**：
  - 剪贴板诊断：`scripts\dev.bat -Example clipprobe`（[`clipprobe.rs`](crates/flyclip-core/examples/clipprobe.rs)）
  - 选区抓词流水线诊断：`scripts\dev.bat -Example spike`（[`spike.rs`](crates/flyclip-core/examples/spike.rs)）
  - 钩子链路自检：`scripts\dev.bat -Example hooktest`（[`hooktest.rs`](crates/flyclip-core/examples/hooktest.rs)）
  - 语料库批量解析验证：`scripts\dev.bat -Example corpus`（[`corpus.rs`](crates/flyclip-ext/examples/corpus.rs)）
- 🌐 **数据维护脚本**：
  - IANA TLD 域名库同步：[`scripts/update_tld.py`](scripts/update_tld.py)

---

## 5. AI Agent 核心开发军规

1. 🚨 **Git 提交红线**：**严禁在未经用户明确指令允许时执行 `git commit`**。
2. ⚡ **UI 异步原则**：UI 线程禁止执行同步 IO、扫描大目录或阻塞等待，一律放后台线程并通过 `cx.defer` / `cx.notify` 回调。
3. 🌐 **国际化规范**：禁止硬编码中文，修改 UI 文案须在 [`zh-CN.yml`](crates/flyclip-ui/locales/zh-CN.yml) 与 [`en.yml`](crates/flyclip-ui/locales/en.yml) 同步添加并在 `i18n.rs` 封装。
4. 🧪 **验证标准**：任务完成前必须依次执行验证：
   - `cargo check --workspace`（0 警告，0 错误）
   - `cargo test --workspace`（100% 通过）
   - `cargo fmt --check`（代码格式统一）
