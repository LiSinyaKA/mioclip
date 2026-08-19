# FlyClip AI Agent 指南 (AGENTS.md)

本文档是 **FlyClip** 代码库的结构大纲、规范索引与核心守则，供 AI 助手（Antigravity, Cursor, Copilot 等）快速查阅。

---

## 1. 模块结构索引

| Crate / 目录 | 职责与定位 | 关键文件 |
| :--- | :--- | :--- |
| **`crates/flyclip`** | 程序入口、选区抓词状态机、系统托盘、热键、配置持久化 | [`src/app.rs`](file:///D:/program/my/flyclip/crates/flyclip/src/app.rs), [`src/settings.rs`](file:///D:/program/my/flyclip/crates/flyclip/src/settings.rs) |
| **`crates/flyclip-ui`** | GPUI 界面（Action Bar、设置面板）、主题系统、内置图标库、i18n | [`src/bar_view.rs`](file:///D:/program/my/flyclip/crates/flyclip-ui/src/bar_view.rs), [`src/settings_view.rs`](file:///D:/program/my/flyclip/crates/flyclip-ui/src/settings_view.rs) |
| **`crates/flyclip-ext`** | PopClip 扩展清单解析、Matcher 匹配引擎、动作编译器 | [`src/matching.rs`](file:///D:/program/my/flyclip/crates/flyclip-ext/src/matching.rs), [`src/runtime.rs`](file:///D:/program/my/flyclip/crates/flyclip-ext/src/runtime.rs) |
| **`crates/flyclip-exec`** | 扩展执行引擎（Node.js, Python, PowerShell, Shell, URL 模板） | [`src/lib.rs`](file:///D:/program/my/flyclip/crates/flyclip-exec/src/lib.rs) |
| **`crates/flyclip-core`** | 基础模型、URL 规则双遍匹配、进程检测与字符串工具 | [`src/url_rules.rs`](file:///D:/program/my/flyclip/crates/flyclip-core/src/url_rules.rs) |
| **`docs/`** | 架构设计、交互规范、图标标准与规则文档目录 | 详见下方文档索引 |

---

## 2. 核心设计与规范文档索引

开发相关功能前，**必须优先阅读** 对应领域的规范文档：

- 🎨 **图标设计与图标库规范**：[`docs/ICONS.md`](file:///D:/program/my/flyclip/docs/ICONS.md)
  - 24×24 视口、2px stroke、`round/round` 端点、`fill="none"`（Lucide / Tabler 规范）；
  - 45+ 内置图标库目录与 5 步新增图标流程。
- 🖥️ **GPUI 界面与交互指南**：[`docs/GPUI_UI_GUIDELINES.md`](file:///D:/program/my/flyclip/docs/GPUI_UI_GUIDELINES.md)
  - Theme Token 色彩、深浅色模式切换、卡片间距、120 FPS 性能规范。
- 🧩 **扩展系统规范**：[`docs/EXTENSIONS.md`](file:///D:/program/my/flyclip/docs/EXTENSIONS.md)
  - PopClip 兼容模型、Extension Manifest 字段、脚本与选项定义。
- 🚫 **应用与网址排除规则系统**：[`docs/RULES.md`](file:///D:/program/my/flyclip/docs/RULES.md)
  - 进程通配符、多层级 URL 规则（`!` 白名单、`*`、`regex:`）、600ms TTL LRU 缓存。
- 🎯 **选区捕获与弹出机制设计**：[`docs/POPUP_LOGIC.md`](file:///D:/program/my/flyclip/docs/POPUP_LOGIC.md)
  - 鼠标手势状态机、UIA 四阶抓词流水线、智能可编辑性探测、避让与翻转布局算法。
- 📋 **产品需求与行为定义**：[`docs/REQUIREMENTS.md`](file:///D:/program/my/flyclip/docs/REQUIREMENTS.md)
- 🗺️ **功能路线图**：[`docs/ROADMAP.md`](file:///D:/program/my/flyclip/docs/ROADMAP.md)

---

## 3. AI Agent 核心开发军规

1. 🚨 **Git 提交红线**：**严禁在未经用户明确指令允许时执行 `git commit`**。
2. ⚡ **UI 异步原则**：UI 线程禁止执行同步 IO、扫描大目录或阻塞等待，一律放后台线程并通过 `cx.defer` / `cx.notify` 回调。
3. 🌐 **国际化规范**：禁止硬编码中文，修改 UI 文案须在 [`zh-CN.yml`](file:///D:/program/my/flyclip/crates/flyclip-ui/locales/zh-CN.yml) 与 [`en.yml`](file:///D:/program/my/flyclip/crates/flyclip-ui/locales/en.yml) 同步添加并在 `i18n.rs` 封装。
4. 🧪 **验证标准**：任务完成前必须依次执行验证：
   - `cargo check --workspace`（0 警告，0 错误）
   - `cargo test --workspace`（100% 通过）
   - `cargo fmt --check`（代码格式统一）
