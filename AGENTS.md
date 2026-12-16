# MioClip AI Agent 指南 (AGENTS.md)

本文档是 **MioClip** 代码库的结构大纲、规范索引与核心守则，供 AI 助手（Antigravity, Cursor, Copilot 等）快速查阅。

---

## 1. 模块结构索引

| Crate / 目录 | 职责与定位 | 关键文件 |
| :--- | :--- | :--- |
| **`App.tsx` / `src/ui/`** | NSH 桌面界面（Action Bar、主界面、托盘、规则订阅、用量统计、i18n） | [`App.tsx`](App.tsx), [`src/ui/i18n.ts`](src/ui/i18n.ts) |
| **`ext/mioclip-native`** | NSH 原生桥接扩展（窗口生命周期、快捷键、统计、安装与订阅桥接） | [`src/lib.rs`](ext/mioclip-native/src/lib.rs), [`src/stats.rs`](ext/mioclip-native/src/stats.rs) |
| **`crates/mioclip-runtime`** | 选区抓词后台线程、配置持久化、规则订阅管理、动作目录与调度 | [`src/capture.rs`](crates/mioclip-runtime/src/capture.rs), [`src/settings.rs`](crates/mioclip-runtime/src/settings.rs) |
| **`crates/mioclip-ext`** | PopClip 扩展清单解析、Matcher 匹配引擎、动作编译器 | [`src/matching.rs`](crates/mioclip-ext/src/matching.rs), [`src/runtime.rs`](crates/mioclip-ext/src/runtime.rs) |
| **`crates/mioclip-exec`** | 扩展执行引擎（QuickJS、PowerShell、Shell、URL 模板、按键操作） | [`src/lib.rs`](crates/mioclip-exec/src/lib.rs) |
| **`crates/mioclip-core`** | 基础模型、选区捕获、规则引擎与规则清单校验 | [`src/rules.rs`](crates/mioclip-core/src/rules.rs), [`src/manifest/mod.rs`](crates/mioclip-core/src/manifest/mod.rs) |
| **`docs/`** | 架构设计、交互规范、NSH 开发与规则文档目录 | 详见下方文档索引 |

---

## 2. 核心架构与技术规范

开发相关功能前，**必须优先阅读** 对应领域的规范文档：

- 🎯 **选区捕获与弹出机制设计**：[`docs/POPUP_LOGIC.md`](docs/POPUP_LOGIC.md)
  - 鼠标手势状态机、UIA 四阶抓词流水线、智能可编辑性探测、避让与翻转布局算法。
- 🖥️ **NSH 桌面架构与配置规范**：[`docs/NSH.md`](docs/NSH.md)
  - `settings.json` / `locals.json` 同步边界、NSH 测试与构建方式。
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
  - 剪贴板诊断：`scripts\dev.bat -Example clipprobe`（[`clipprobe.rs`](crates/mioclip-core/examples/clipprobe.rs)）
  - 选区抓词流水线诊断：`scripts\dev.bat -Example spike`（[`spike.rs`](crates/mioclip-core/examples/spike.rs)）
  - 钩子链路自检：`scripts\dev.bat -Example hooktest`（[`hooktest.rs`](crates/mioclip-core/examples/hooktest.rs)）
  - 语料库批量解析验证：`scripts\dev.bat -Example corpus`（[`corpus.rs`](crates/mioclip-ext/examples/corpus.rs)）
- 🌐 **数据维护脚本**：
  - IANA TLD 域名库同步：[`scripts/update_tld.py`](scripts/update_tld.py)

---

## 5. AI Agent 核心开发军规

1. 🚨 **Git 提交红线**：**严禁在未经用户明确指令允许时执行 `git commit`**。
2. ⚡ **UI 异步原则**：前端渲染与交互循环禁止阻塞或高频轮询，耗时 IO/抓词任务留在 Rust 后台线程处理。
3. 🌐 **国际化规范**：禁止硬编码单一语言业务文案，UI 文案须使用 [`src/ui/i18n.ts`](src/ui/i18n.ts) 的 `t(...)` / `english()` 映射中英文。
4. 🧪 **验证标准**：任务完成前必须依次执行验证：
   - `cargo test --workspace` 与 `cargo test --manifest-path ext/mioclip-native/Cargo.toml --lib`
   - `cargo clippy --workspace --all-targets -- -D warnings` 与 `cargo fmt --check`
   - `nsh check` 与 `nsh test tests/App.test.tsx`
