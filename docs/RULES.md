# flyclip 排除规则系统规范与使用指南

> 在特定应用程序或网站中自动划词静默，防止与原生快捷菜单冲突；全局热键始终可手动唤起。

---

## 1. 概述与设计理念

FlyClip 的核心原则是 **「绝不打扰」**。但在以下高频场景中，自动划词弹窗可能会干扰工作流程：
- **专业 IDE 与设计软件**（如 VS Code、Photoshop、AutoCAD）：用户频繁选择代码或图层名称，自带丰富的右键菜单；
- **重度 Web 应用与在线富文本编辑器**（如 Figma、Notion、Google Docs、语雀、飞书）：网站自带浮动格式栏或原生选词动作；
- **特定网页路径**（如 GitHub 代码编辑页 `github.com/*/edit/*`）：需要避免遮挡编辑区域。

为此，FlyClip 实现了多层级的 **应用排除规则（Application Rules）** 与 **网站/网址排除规则（Website & URL Rules）**。

> [!NOTE]
> **热键始终有效**：在被排除的应用或网站中，FlyClip 仅静默自动划词弹窗。用户随时可以通过全局快捷键（默认 `Ctrl + Alt + Q`）手动唤起动作栏。

---

## 2. 应用规则与策略系统（Application Rules）

### 2.1 三档抓词策略（AppCaptureMode）
FlyClip 允许针对不同应用精细化配置抓词策略，彻底解决不同软件的原生冲突：

| 策略档位 | 标识 | 行为说明 | 典型适用场景 |
| :--- | :--- | :--- | :--- |
| **纯 UIA / 延迟模式** | `PureUia` | 选词正常弹窗，**严格禁止注入复制按键**；UIA 读不到时延迟至点击时抓词。 | **MS Office & WPS**（`excel.exe`, `winword.exe`, `powerpnt.exe`, `wps.exe`, `et.exe`, `wpp.exe`）等自带原生浮动格式栏的应用（完美共存，互不打架）。 |
| **完全静默排除** | `Disabled` | 在该应用中**彻底不自动弹窗**（全局热键仍可手动呼出）。 | **Photoshop, AutoCAD, 全屏游戏, VS Code** 等需要纯净操作环境的应用。 |
| **激进剪贴板模式** | `Aggressive` | 划选松手即注入 `Ctrl+C` 模拟按键强行抓词。 | 极少数老旧 MFC 或无 UIA 支持的自研自绘工具。 |

### 2.2 匹配机制
- **进程名精确匹配**：例如 `code` 或 `photoshop.exe`；
- **大小写不敏感**：`Code.exe`、`code.exe`、`CODE` 均视为相同；
- **`.exe` 后缀自适应**：输入 `notepad` 或 `notepad.exe` 均可正确匹配；
- **通配符模糊匹配**：支持 `*` 与 `?`，例如 `*game*` 排除所有包含 game 的进程名。

### 2.3 界面交互体验
在设置界面（`Settings -> Rules -> Applications`）中：
1. **直接输入添加**：在输入框中输入进程名，按回车或点击「添加应用」；
2. **快速切换策略**：点击规则卡片上的策略标签（如 `[完全静默]` / `[纯 UIA (延迟)]` / `[强制剪贴板]`），可一键轮换应用策略；
3. **从运行中的应用选择**：
   - 点击「从运行中的应用选择...」弹出可视化选择器；
   - **后台异步扫描**：通过多线程异步枚举当前桌面窗口与后台进程，主界面 0 阻塞、120 FPS 丝滑响应；
   - **实时搜索过滤**：即时按应用名或窗口标题搜索；
   - **包含后台进程开关**：默认仅展示桌面窗口，开启后显示全部进程；
   - **一键添加与状态标识**：已配置的应用自动标记为「已排除」，避免重复添加；
4. **浏览可执行文件**：点击「📂 浏览 .exe 文件...」，通过系统原生文件对话框精准选取目标程序。

---

## 3. 网站与网址排除规则（Website & URL Rules）

FlyClip 提供了高度灵活且表达力极强的网址匹配语法：

### 3.1 规则语法一览

| 规则语法 | 示例 | 匹配目标 | 说明 |
| :--- | :--- | :--- | :--- |
| **精确域名** | `figma.com` | `https://figma.com`<br>`https://figma.com/file/123` | **仅匹配主域名**，不会误拦截 `docs.figma.com` |
| **子域名通配符** | `*.github.com` | `https://github.com`<br>`https://gist.github.com`<br>`https://raw.github.com` | 匹配该域名及其**所有子域名** |
| **路径通配符** | `github.com/*/edit/*` | `https://github.com/org/repo/edit/main/file.rs` | 仅在代码编辑页面静默，浏览仓库时依然正常弹窗 |
| **白名单例外 (`!`)** | `!docs.figma.com` | `https://docs.figma.com/guide` | **优先级最高**。即使被通配符规则排除，白名单地址依然自动弹窗 |
| **正则表达式 (`regex:`)** | `regex:.*notion\\.site/p/.*` | `https://workspace.notion.site/p/doc123` | 匹配复杂动态 URL 模式，全局自动缓存编译状态 |

### 3.2 典型配置示例

#### 场景 1：排除 Figma 设计器，但保留文档与社区
- 添加规则：`figma.com`（排除设计器主站）
- 结果：`https://figma.com/design/xxx` 静默，而 `https://docs.figma.com` 正常弹窗。

#### 场景 2：排除全部 GitHub 页面，但在 Release 下载页放行
- 添加规则 1：`*.github.com`（排除全部 GitHub 域）
- 添加规则 2：`!github.com/*/releases/*`（白名单放行 Release 发布页）

---

## 4. 浏览器识别与 URL 提取架构

FlyClip 针对现代浏览器环境构建了深度的系统级适配：

```mermaid
flowchart TD
    A[选中文本事件] --> B{前台窗口是浏览器?}
    B -- 否 --> C[检查选中文本是否显式 URL]
    B -- 是 --> D{检查 窗口标题 + 10s TTL 缓存}
    D -- 命中 标题未变 --> E[0ms 得到网页 URL]
    D -- 未命中/新网页 --> F[ToolBar 顶层工具栏范围限定查找]
    F -- 成功 --> G[写入 (HWND, Title) 缓存] --> E
    F -- 失败/无权限 --> H[回退：提取窗口标题分词/品牌]
    E --> I[执行 URL 规则双遍匹配: 1.白名单 2.黑名单]
    H --> I
    C --> I
    I -- 匹配排除 --> J[静默当前划词]
    I -- 未匹配 --> K[正常弹出动作条]
```

### 4.1 浏览器支持范围
- **Chromium 全系内核**：Google Chrome、Microsoft Edge、Brave、Vivaldi、Opera、Arc、360 极速浏览器等（自动识别 `Chrome_WidgetWin_1` 窗口类）；
- **Gecko / Firefox 内核**：Mozilla Firefox、Firefox Developer Edition、Zen Browser、Waterfox 等（自动识别 `MozillaWindowClass` 窗口类）。

### 4.2 核心性能保障
1. **“窗口标题 + 10s TTL”双重智能缓存**：按 `(HWND, WindowTitle)` 维护槽位。只要标签页没有发生导航跳转，窗口标题恒定不变，**划词触发 0ms 瞬间命中返回**，杜绝 99% 的 UIA 查询开销。
2. **ToolBar 顶层工具栏范围限定（ToolBar-Scoped Search）**：针对新打开网页冷启动，代码优先在顶层 `ToolBar`（仅 ~20 个按钮）内检索，**彻底隔离了包含上万个 DOM 节点的网页正文 Document**，将新页面冷启动耗时从 400ms 压缩至 **< 1ms**。
3. **浏览器进程精准直达**：各浏览器专属 ID 单点检索（Edge 只查 `addressEditBox`，Firefox 只查 `urlbar-input`，Chrome 只查 `view_1020`），杜绝全树盲目试错遍历。
4. **LRU 自动淘汰**：最多维护 16 个活跃浏览器窗口缓存，防止长时间运行下的内存泄露。
5. **零内存分配切片解析（Zero Allocation）**：URL 结构拆解采用字符串切片原地计算，不产生临时堆内存分配。
6. **窗口标题回退匹配**：在 UIA 因权限受限读不到 URL 时，自动从窗口标题（如 `“FlyClip · GitHub - Google Chrome”`）提取品牌名智能识别。

---

## 5. 性能基准测试（Benchmarks）

规则系统经过严格的性能优化与 Criterion 基准压测验证，实测数据如下（每秒千万次级别吞吐）：

| 压测项目 | 场景 | 实测均值耗时 | 吞吐量 |
| :--- | :--- | :--- | :--- |
| **`exact_app_match`** | 进程名精确匹配 | **`35.61 ns`** | ~2800 万次/秒 |
| **`ascii_glob_match`** | ASCII 域名通配符匹配 | **`39.59 ns`** | ~2520 万次/秒 |
| **`whitelist_exception`** | 白名单例外优先命中 | **`142.27 ns`** | ~702 万次/秒 |
| **`exact_domain_match`** | 精确域名切片匹配 | **`232.30 ns`** | ~430 万次/秒 |
| **`regex_cached_match`** | 正则规则带 `Arc<Regex>` 缓存匹配 | **`681.86 ns`** | ~146 万次/秒 |
| **`large_100_rules_hit`** | 100 条复杂规则全量扫描 | **`23.74 µs`**（0.02ms） | ~4.2 万次/秒 |

本地运行基准测试：
```bash
cargo bench -p flyclip-core
```
