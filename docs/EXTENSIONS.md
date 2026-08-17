# FlyClip 扩展规范与开发指南 (Extension Specification)

本文档定义了 FlyClip 的扩展生态规范、动作类型分类准则以及跨平台开发最佳实践。

---

## 🌟 核心设计准则与动作选型优先级

为了保证 FlyClip 扩展生态的**跨平台一致性（Windows / macOS / Linux）**、**极致轻量（常驻内存 < 15MB）** 与 **零外部重型依赖**，FlyClip 制定了严格的动作选型优先级：

| 动作类型 | 优先级 | 跨平台属性 | 适用场景与规范要求 |
| :--- | :--- | :--- | :--- |
| **URL 动作 (`url`)** | 🥇 **推荐首选** | 🌐 全平台通用 | 搜索引擎、在线翻译、网页跳转、Web API 检索 |
| **JavaScript (`javascript`)** | 🥇 **推荐首选** | 🌐 全平台通用 | **全功能通用业务逻辑**。基于纯嵌入式 QuickJS，支持调用本地命令 (`flyclip.run`) 与网络请求 (`flyclip.fetch`) |
| **模拟按键 (`key combo`)** | 🥈 **次选** | 🌐 平台通用 | 快捷键触发（如 `ctrl c`、`ctrl v`） |
| **PowerShell (`.ps1` / `shell script`)** | ⚠️ **不推荐作为首选** | 🪟 **[Windows 专属]** | **仅当必须调用 Windows .NET / Win32 特有 API 时作为逃生通道使用** |
| **POSIX Shell (`.sh` / Bash)** | ⚠️ **不推荐作为首选** | 🍎 **[macOS / Linux 专属]** | 仅用于 POSIX 特有脚本，不具备跨平台通用性 |

> ### 🛑 为什么强烈不推荐使用 `.ps1` 或 `.sh`？
> 1. **破坏跨平台能力**：`.ps1` 在 macOS/Linux 上默认无法运行，`.sh` 在 Windows 上需要额外环境。
> 2. **JavaScript 已天然具备本地命令调用能力**：通过 `flyclip.run("cmd", ["args"])`，可以在 JS 内部跨平台派生子进程，由 Rust 底层统一调度，写一次即可全平台通用！
> 3. **零笨重依赖**：FlyClip 内置轻量 QuickJS，**绝对不依赖 WebView2 (150MB+ 内存) 或外部 Node.js**，亚毫秒冷启动。

---

## 🛠️ 核心开发实战示例

### 示例 1：全平台通用 URL 搜索扩展

```yaml
name: 百度搜索
identifier: com.flyclip.extension.baidu-search
description: 在百度中搜索选中文本
icon: iconify:simple-icons:baidu
actions:
  - title: 百度
    url: https://www.baidu.com/s?wd=***
    requirements: [text]
```

---

### 示例 2：纯 JavaScript 文本处理扩展（跨平台标准）

```yaml
name: 驼峰命名风格转换
identifier: com.flyclip.extension.camel-case
description: 将下划线或空格文本转换为 camelCase
icon: Aa
actions:
  - title: 转换为驼峰
    javascript: |
      const text = flyclip.input.text.trim();
      return text.replace(/[-_\s]+(.)?/g, (_, c) => c ? c.toUpperCase() : "");
    requirements: [text]
    after: paste-result
```

---

### 示例 3：JavaScript 跨平台调用本地 CLI 命令 (`flyclip.run`)

> 💡 **最佳实践**：无需编写平台专用的 `.ps1` 或 `.sh`，直接在 JS 中调用跨平台命令行工具。

```yaml
name: Git 状态速览
identifier: com.flyclip.extension.git-status
icon: iconify:simple-icons:git
actions:
  - title: Git 状态
    javascript: |
      // 调用本地 git 命令行工具 (Rust 跨平台派生子进程)
      const res = flyclip.run("git", ["status", "--short"]);
      if (res.code !== 0) {
        return `Git 错误: ${res.stderr}`;
      }
      return res.stdout.trim() || "工作区干净";
    requirements: [text]
    after: show-result
```

---

### 示例 4：调用本地/远程 HTTP 服务（以 Pot Desktop 与 STranslate 为例）

```yaml
name: Pot 划词翻译
identifier: com.flyclip.extension.pot-desktop
icon: Pot
options:
  - identifier: port
    label: Pot 本地服务端口
    type: string
    default value: "60828"
actions:
  - title: Pot 翻译
    javascript: |
      const text = flyclip.input.text.trim();
      const port = flyclip.options.port || "60828";
      // 发送本地 HTTP 请求到 Pot Desktop API
      await flyclip.fetch(`http://127.0.0.1:${port}/api/translate`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ text })
      });
    requirements: [text]
```

---

### 示例 5：平台标记与 WebDAV 跨设备同步友好规范（STranslate 示例）

> 💡 **WebDAV 同步哲学**：
> 当用户在 Windows 上配置了仅支持 Windows 的专属扩展（如 STranslate），通过 WebDAV / 网盘将配置同步至 macOS / Linux 时：
> - **允许无损安装并保留所有用户配置与插件文件**（不会报错阻断同步流程）。
> - 运行引擎根据 `platforms: [windows]` 发现当前不在目标平台时，**自动在 UI 中置灰并静默禁用该动作**。
> - 一旦配置同步回 Windows 设备，自动无缝恢复可用！

```yaml
name: STranslate 翻译
identifier: com.flyclip.extension.stranslate
icon: ST
platforms: [windows] # 标记仅在 Windows 下激活，多端同步自动静默适配
options:
  - identifier: port
    label: HTTP 端口
    type: string
    default value: "50020"
actions:
  - title: STranslate
    javascript: |
      const text = flyclip.input.text.trim();
      const port = flyclip.options.port || "50020";
      await flyclip.fetch(`http://127.0.0.1:${port}/text?content=${encodeURIComponent(text)}`);
    requirements: [text]
```

---

### 示例 5：带多维 Options 参数配置的跨平台 JS 扩展

```yaml
name: Base64 编解码
identifier: com.flyclip.extension.base64-tool
icon: B64
options:
  - identifier: mode
    label: 默认操作模式
    type: multiple
    values: [encode, decode]
    value labels: [编码 (Encode), 解码 (Decode)]
    default value: encode
  - identifier: url_safe
    label: URL 安全替换 (- 与 _)
    type: boolean
    default value: false

actions:
  - title: Base64 处理
    javascript: |
      const text = flyclip.input.text;
      const mode = flyclip.options.mode;
      const urlSafe = flyclip.options.url_safe === true || flyclip.options.url_safe === "1";

      if (mode === "encode") {
        let b64 = btoa(unescape(encodeURIComponent(text)));
        if (urlSafe) b64 = b64.replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
        return b64;
      } else {
        let raw = text;
        if (urlSafe) raw = raw.replace(/-/g, "+").replace(/_/g, "/");
        return decodeURIComponent(escape(atob(raw)));
      }
    requirements: [text]
    after: paste-result
```

---

### 示例 6：平台专属 PowerShell 脚本（⚠️ 仅限 Windows 逃生通道）

> ⚠️ 仅当需要直接调用 Windows 原生 .NET 类库（如 `[System.Security.Cryptography]`）且无法通过通用 JS / CLI 实现时使用。必须声明 `platforms: [windows]`。

```yaml
name: Windows 原生哈希计算
identifier: com.flyclip.extension.win-hash
platforms: [windows] # 明确限制仅在 Windows 平台加载
actions:
  - title: SHA256 (PowerShell)
    shell script: |
      $bytes = [System.Text.Encoding]::UTF8.GetBytes($env:FLYCLIP_TEXT)
      $sha = [System.Security.Cryptography.SHA256]::Create().ComputeHash($bytes)
      Write-Host -NoNewline ([BitConverter]::ToString($sha).Replace('-','').ToLower())
    requirements: [text]
    after: paste-result
```

---

## 📌 Host API 与标准内置函数速查表

### 1. FlyClip 宿主特权能力 (`flyclip.*`)

| API | 类型 | 说明 |
| :--- | :--- | :--- |
| `flyclip.input.text` | `String` | 当前选中的文本字符串（经过正则/规则收窄） |
| `flyclip.input.fullText` | `String` | 原始完整选中文本 |
| `flyclip.options.<id>` | `String \| Boolean` | 读取在设置中配置的参数选项值（布尔选项为 `true`/`false`，字符串/单选为 `String`） |
| `flyclip.readClipboard()` | `Function` | 读取当前系统剪贴板纯文本内容 |
| `flyclip.copy(text)` / `copyText(text)` | `Function` | 将指定文本写入系统剪贴板 |
| `flyclip.paste(text?)` / `pasteText(text?)` | `Function` | 写入剪贴板并模拟 Ctrl+V 粘贴到焦点光标处 |
| `flyclip.openUrl(url)` | `Function` | 使用默认浏览器打开指定 URL |
| `flyclip.pressKey(combo)` | `Function` | 硬件级模拟键盘快捷键（如 `"ctrl c"`） |
| `flyclip.showText(text)` | `Function` | 在 FlyClip 悬浮栏上展示提示字符串 |
| `flyclip.run(command, args)` | `Function` | 调用本地外部命令行程序，返回 `{ stdout, stderr, code }` |
| `flyclip.fetch(url, options)` | `Async Function` | 原生 HTTP 网络请求，返回包含 `.ok`, `.status`, `.text()`, `.json()` 的响应对象 |

### 2. 标准内置全局函数（直接裸调用，无需前缀）

| 全局函数 | 示例 | 说明 |
| :--- | :--- | :--- |
| `sleep(ms)` / `wait(ms)` | `await sleep(100);` | 异步延时等待指定毫秒数 |
| `btoa(str)` | `btoa("hello")` | 标准 Base64 编码 |
| `atob(b64)` | `atob("aGVsbG8=")` | 标准 Base64 解码 |
| `JSON.parse` / `stringify` | `JSON.parse(str)` | 标准 JSON 序列化与解析 |
| `console.log` / `print` | `console.log("val")` | 调试日志输出 |

---

## 🔗 URL Scheme (`flyclip://`) 一键安装与在线更新规范

为了免去用户手动复制保存配置文件的繁琐步骤，并支持后续版本检测与无感自动更新，FlyClip 注册了系统级自定义协议 `flyclip://`：

### 1. 远程在线 URL 安装（自动绑定更新源）

```
flyclip://install-extension?url=<ENCODED_URL>&id=<EXT_ID>&name=<EXT_NAME>
```

- **参数**：
  - `url`：远程 `.flyclipextz` 压缩包或 `Config.yaml` 地址（如 `https://flyclip-app.github.io/downloads/extensions/GoogleTranslate.flyclipextz`）。
  - `id`：扩展唯一标识符（如 `com.flyclip.extension.google-translate`）。
  - `name`：扩展显示名称。
- **行为**：FlyClip 客户端在后台下载并解压注册扩展，同时在 `settings.json` 中将该 `url` 记录为该扩展的 `update_source`。后续在偏好设置中点击「检查更新」时，客户端会自动对比远程最新版本并支持一键升级！

### 2. 内联代码 Snippet 直接载入

```
flyclip://install-extension?name=<NAME>&data=<ENCODED_YAML_SNIPPET>
```

- **参数**：
  - `data`：经过 URL Percent-Encoding 编码的以 `# flyclip` 开头的完整 YAML / JSON 配置内容。
- **行为**：客户端接收到协议呼起后直接在内存中解析并写入用户扩展目录，无需经过系统剪贴板或下载文件。
