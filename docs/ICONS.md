# FlyClip 图标设计规范与图标库指南

本文档规定了 FlyClip 划词动作栏（Action Bar）与设置面板中的图标设计规范、图标库目录，以及为系统添加新图标的完整开发流程。

---

## 1. 设计规范与视觉标准

为了确保 FlyClip 在各种屏幕分辨率、缩放比例（DPI Scaling）以及深浅色主题下都呈现出极其精致、统一、锐利的现代视觉质感，所有图标必须严格遵循以下规范：

| 属性维度 | 规范标准 | 详细要求与说明 |
| :--- | :--- | :--- |
| **视口网格 (ViewBox)** | `0 0 24 24` | 基础网格为 24×24 像素，元素在 24 像素网格内居中对齐，留出 2px 安全边距 |
| **描边粗细 (Stroke)** | `stroke-width="2"` | 全局统一 2px 线性轮廓描边，严禁混合使用不同粗细 |
| **端点与拐角 (Caps/Joins)** | `round / round` | `stroke-linecap="round"` 与 `stroke-linejoin="round"`，保证拐角与末梢圆润一致 |
| **填充模式 (Fill)** | `fill="none"` | 纯线性 Outline 风格，严禁使用面状填充（除特定极小圆点外） |
| **着色与着墨 (Color)** | `stroke="currentColor"` 或 `stroke="#ffffff"` | 方便在 GPUI 渲染管道中依据主题色（深色高亮、浅色文字）进行无缝着色 |
| **参考规范来源** | **Lucide / Tabler / Heroicons** | 推荐优先选用 [Lucide Icons](https://lucide.dev/icons/)、[Tabler Icons](https://tabler.io/icons) 或 [Heroicons (24 Outline)](https://heroicons.com/) |

### SVG 标准模板示例

```xml
<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <!-- Path / Shape definitions -->
</svg>
```

---

## 2. 内置精选图标库索引与分类

FlyClip 内置了 45+ 款高频扩展图标，覆盖翻译、AI、文本编辑、代码开发、日常工具与快捷动作等场景：

### 2.1 翻译与词典 (Translation & Reference)
| 图标 ID | 中文名 | 英文名 | 常见用途 / 别名 |
| :--- | :--- | :--- | :--- |
| `translate` | 翻译 | Translate | 多语言翻译、Google 翻译、DeepL (`fanyi`, `language`) |
| `book` | 词典 / 书籍 | Book / Dict | 查词典、百科、读书笔记 (`dict`, `dictionary`) |

### 2.2 AI 与大语言模型 (AI & Intelligence)
| 图标 ID | 中文名 | 英文名 | 常见用途 / 别名 |
| :--- | :--- | :--- | :--- |
| `sparkles` | AI / 智能 | AI / Smart | AI 润色、扩写、改写、提示词 (`ai`, `gpt`) |
| `bot` | 机器人 / 助手 | Bot / Assistant | ChatGPT、Claude 对话机器人助手 (`robot`, `assistant`) |
| `wand` | 魔法提炼 / AI | Magic / Wand | AI 提炼要点、生成摘要 (`magic`, `summarize`, `summary`) |
| `brain` | 思考 / 分析 | Brain / Think | 深度推理、思维导图、脑图分析 (`think`, `mind`) |
| `chat` | 对话 / 消息 | Chat / Message | 发送给 AI 对话、Prompt 交互 (`message`, `comment`) |

### 2.3 文本编辑与写作 (Text & Editing)
| 图标 ID | 中文名 | 英文名 | 常见用途 / 别名 |
| :--- | :--- | :--- | :--- |
| `edit` | 编辑 / 铅笔 | Edit / Pencil | 编辑文本、修改内容 (`pencil`, `write`) |
| `scissors` | 剪切 / 裁剪 | Scissors / Cut | 剪切文本、分词裁剪 (`cut`) |
| `highlighter` | 高亮 / 标注 | Highlighter | 荧光笔标记、划线高亮 (`highlight`, `marker`) |
| `quote` | 引用 / 引号 | Quote | 格式化为 Markdown 引用、加引号 (`quotes`) |
| `file-text` | 文档 / 笔记 | Document / Note | 新建便签、导出文本到笔记软件 (`doc`, `document`, `note`) |
| `list-todo` | 待办 / 清单 | Todo / List | 添加为待办任务、生成任务清单 (`todo`, `list`, `task`) |
| `hash` | 统计 / 计数 | Hash / Count | 字数统计、Token 计数、字符统计 (`count`, `number`) |
| `upper` | 大写转换 (A) | Uppercase (A) | 文本转大写 |
| `lower` | 小写转换 (a) | Lowercase (a) | 文本转小写 |

### 2.4 代码与开发工具 (Coding & Developer)
| 图标 ID | 中文名 | 英文名 | 常见用途 / 别名 |
| :--- | :--- | :--- | :--- |
| `code` | 代码 | Code | 代码高亮、转为代码块 (`script`) |
| `terminal` | 终端 / 运行 | Terminal | 在终端中运行命令、执行 Shell (`cmd`, `shell`, `bash`) |
| `braces` | JSON / 括号 | Braces / JSON | JSON 格式化、加括号包裹 (`json`, `brackets`) |
| `database` | 数据库 / 表格 | Database / SQL | 执行 SQL 查询、数据库记录检索 (`db`, `sql`) |

### 2.5 网络、链接与分享 (Web, Sharing & Connectivity)
| 图标 ID | 中文名 | 英文名 | 常见用途 / 别名 |
| :--- | :--- | :--- | :--- |
| `globe` | 网页 / 浏览 | Web / Globe | 浏览器打开、跨国搜索 (`web`, `internet`, `browser`) |
| `link` | 链接 | Link | 超链接识别与打开 (`url`) |
| `external-link` | 外部打开 | External Link | 在默认外部应用/浏览器中跳转 (`open`, `external`) |
| `compass` | 指南针 / 导航 | Compass / Nav | 网址导航、地点探索 (`nav`, `explore`) |
| `share` | 分享 | Share | 系统分享菜单、社交平台分享 |
| `send` | 发送 / 推送 | Send / Push | 发送消息到 Telegram / 微信 / Webhook (`push`, `publish`) |
| `mail` | 邮件 | Mail | 新建邮件草稿、发送选中文本 (`email`) |
| `download` | 下载 | Download | 下载所选链接、导出到本地 (`save`) |

### 2.6 实用效率工具 (Utilities & Productivity)
| 图标 ID | 中文名 | 英文名 | 常见用途 / 别名 |
| :--- | :--- | :--- | :--- |
| `calculator` | 计算器 | Calculator | 选区数学算式求值 (`calc`, `math`) |
| `clock` | 时间 / 定时 | Clock / Time | 时间戳转换、倒计时、插入当前时间 (`time`, `timer`) |
| `calendar` | 日历 / 日期 | Calendar / Date | 识别日期添加到日历日程 (`date`, `schedule`) |
| `qr-code` | 二维码 | QR Code | 将选中文字生成二维码、识别二维码 (`qr`, `qrcode`, `barcode`) |
| `image` | 图片 / OCR | Image / OCR | 截图 OCR 文字识别、图床上传 (`img`, `picture`, `ocr`) |
| `wrench` | 工具箱 | Tool | 快捷小工具、综合配置 (`tool`, `settings`, `fix`) |

### 2.7 状态标记与安全 (Tags, Security & Quick Actions)
| 图标 ID | 中文名 | 英文名 | 常见用途 / 别名 |
| :--- | :--- | :--- | :--- |
| `zap` | 闪电 / 快捷 | Fast / Zap | 快速执行、一键自动化 (`flash`, `bolt`, `fast`) |
| `rocket` | 火箭 / 效率 | Rocket | 启动器、极速响应 (`launch`, `speed`) |
| `star` | 收藏 / 标记 | Star | 收藏到剪贴板星标库 (`favorite`) |
| `bookmark` | 书签 / 标记 | Bookmark | 加入书签列表 (`mark`) |
| `pin` | 固定 / 图钉 | Pin | 窗口置顶、便签固定 |
| `tag` | 标签 | Tag | 打标签、文本分类 (`label`) |
| `lock` | 加密 / 安全 | Lock / Security | 文本加解密、敏感数据脱敏 (`security`, `password`) |
| `key` | 密钥 / 密码 | Key / Secret | 密码管理、API Token 处理 (`secret`, `token`) |
| `shield` | 安全 / 防护 | Shield / Safe | 安全校验、隐私保护 (`safe`, `protect`) |
| `copy` | 复制 | Copy | 原生复制动作 (`clipboard`) |
| `paste` | 粘贴 | Paste | 原生粘贴动作 |
| `search` | 搜索 | Search | 原生搜索动作 (`find`) |

---

## 3. 如何为 FlyClip 新增图标（开发者指南）

若需引入新的图标支持，仅需按照以下 5 个步骤操作：

### 步骤 1：获取符合规范的 SVG 文件
从 [Lucide](https://lucide.dev/icons/)、[Tabler](https://tabler.io/icons) 下载所需图标，保存至：
`crates/flyclip-ui/assets/icons/<icon_id>.svg`

> 确认 `<svg>` 标签属性为 `width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"`。

### 步骤 2：在 `assets.rs` 中注册二进制资源
在 `crates/flyclip-ui/src/assets.rs` 的 `ICONS` 数组中添加：
```rust
("icons/<icon_id>.svg", include_bytes!("../assets/icons/<icon_id>.svg")),
```

### 步骤 3：在 `bar_view.rs` 中扩展 `Icon` 枚举
在 `crates/flyclip-ui/src/bar_view.rs` 中：
1. 在 `pub enum Icon` 添加变体：
   ```rust
   pub enum Icon {
       // ...
       MyNewIcon,
   }
   ```
2. 在 `impl Icon::path` 中增加映射：
   ```rust
   Self::MyNewIcon => Some("icons/<icon_id>.svg"),
   ```

### 步骤 4：在 `LIBRARY_ICONS` 列表中添加图标元数据
在 `crates/flyclip-ui/src/bar_view.rs` 的 `LIBRARY_ICONS` 常量中添加：
```rust
LibraryIconInfo {
    id: "<icon_id>",
    name_zh: "<中文名称>",
    name_en: "<英文名称>",
    icon: Icon::MyNewIcon,
},
```

### 步骤 5：在 `named_icon` 中添加 PopClip 别名解析
在 `named_icon(name: &str)` 函数中添加常用别名：
```rust
"<icon_id>" | "<alias1>" | "<alias2>" => Some(Icon::MyNewIcon),
```

完成后运行 `cargo test --workspace` 验证测试与格式即可。
