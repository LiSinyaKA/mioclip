# FlyClip 工具与工程维护指南 (TOOLS.md)

本文档是 **FlyClip** 的工具维护分类专用手册，汇总了项目日常开发、诊断调试、数据更新、图标维护、性能分析及打包发布的全部工具集与使用说明。

---

## 1. 构建与发布工具 (Build & Release Scripts)

项目所有构建脚本均位于 [`scripts/`](../scripts) 目录下，提供了 PowerShell 原生脚本与 Windows 双击快捷批处理（`.bat`）：

| 脚本文件 | 适用场景 | 核心功能与说明 |
| :--- | :--- | :--- |
| [`scripts/dev.bat`](../scripts/dev.bat) / [`dev.ps1`](../scripts/dev.ps1) | 日常调试 | 以 Debug 模式运行并保留控制台，实时输出 `tracing` 日志 |
| [`scripts/release.bat`](../scripts/release.bat) / [`release.ps1`](../scripts/release.ps1) | 发布构建 | 运行 test + clippy 校验，构建 Release 单文件并输出体积报告至 `dist/` |
| [`scripts/release-run.bat`](../scripts/release-run.bat) | 本地试用 | 自动构建 Release 版并直接运行验证真实手感 |
| [`scripts/package-installer.bat`](../scripts/package-installer.bat) / [`package-installer.ps1`](../scripts/package-installer.ps1) | 安装包制作 | 打包标准 Windows 安装包（Inno Setup 自动化构建） |
| [`scripts/package-portable.bat`](../scripts/package-portable.bat) / [`package-portable.ps1`](../scripts/package-portable.ps1) | 便携版制作 | 打包绿色便携版 Zip，自带 `flyclip.portable` 引导标记与独立 `data/` 目录 |

---

## 2. 诊断探针与测试工具 (Diagnostic Probes & Verifiers)

针对 Windows 选区、底层钩子、剪贴板争用与扩展兼容性，提供了专用独立探针工具：

### 2.1 剪贴板诊断探针 (`clipprobe`)
- **位置**：[`crates/flyclip-core/examples/clipprobe.rs`](../crates/flyclip-core/examples/clipprobe.rs)
- **运行方式**：`scripts\dev.bat -Example clipprobe` 或 `cargo run -p flyclip-core --example clipprobe`
- **用途**：诊断系统剪贴板被哪个进程（如 GameViewer、输入法、截图工具）占用，测量锁争用毫秒数，自检 OLE 读取链路。

### 2.2 选区抓词流水线诊断 (`spike`)
- **位置**：[`crates/flyclip-core/examples/spike.rs`](../crates/flyclip-core/examples/spike.rs)
- **运行方式**：`scripts\dev.bat -Example spike` 或 `cargo run -p flyclip-core --example spike`
- **用途**：在真实应用中手动划词，打印 UIA TextPattern、光标下元素探测、坐标与 OLE 剪贴板兜底的每层抓词结果与耗时。

### 2.3 底层鼠标钩子自检 (`hooktest`)
- **位置**：[`crates/flyclip-core/examples/hooktest.rs`](../crates/flyclip-core/examples/hooktest.rs)
- **运行方式**：`scripts\dev.bat -Example hooktest` 或 `cargo run -p flyclip-core --example hooktest`
- **用途**：自检全局 `WH_MOUSE_LL` 钩子链路、拖拽手势欧式距离判定、双击/三击状态机流转。

### 2.4 PopClip 官方扩展语料库验证 (`corpus`)
- **位置**：[`crates/flyclip-ext/examples/corpus.rs`](../crates/flyclip-ext/examples/corpus.rs)
- **运行方式**：`scripts\dev.bat -Example corpus` 或 `cargo run -p flyclip-ext --example corpus`
- **用途**：批量对 PopClip 官方 217 个扩展语料进行配置解析、正则编译、动作编译器及按键映射一致性验证。

---

## 3. 性能分析与画像工具 (Profiling & Benchmark Tools)

针对 120 FPS 流畅度与极低内存常驻要求，提供了基准测试与画像探针：

| 工具名称 | 源码位置 | 核心用途 |
| :--- | :--- | :--- |
| **GPUI 渲染性能画像** | [`crates/flyclip/examples/profile_gpui.rs`](../crates/flyclip/examples/profile_gpui.rs) | 统计 Action Bar 与设置面板在 120Hz 下的帧时间、重绘抖动与 GPU 渲染开销 |
| **内存与 Working Set 画像** | [`crates/flyclip/examples/profile_memory.rs`](../crates/flyclip/examples/profile_memory.rs) | 监控常驻内存、GC/Trim 策略执行前后物理内存变化 |
| **核心抓词基准测试** | [`crates/flyclip-core/benches/core_benchmarks.rs`](../crates/flyclip-core/benches/core_benchmarks.rs) | 使用 Criterion 压测 URL 规则双遍匹配、TLD 探测与字符串清洗性能 |
| **实体匹配基准测试** | [`crates/flyclip-ext/benches/detect_benchmarks.rs`](../crates/flyclip-ext/benches/detect_benchmarks.rs) | 压测复杂 Markdown 文本中 URL、邮箱及路径正则匹配吞吐量 |

---

## 4. 数据维护与同步工具 (Data Sync & Maintenance)

### 4.1 IANA 顶级域名库自动同步 (`update_tld.py`)
- **位置**：[`scripts/update_tld.py`](../scripts/update_tld.py)
- **运行方式**：`python scripts/update_tld.py`
- **功能**：自动从 IANA 官方源拉取最新 Root Zone TLD 列表，生成经过 ASCII 排序的超高速（~10ns）二分查找代码并更新至 [`crates/flyclip-core/src/tld.rs`](../crates/flyclip-core/src/tld.rs)。

---

## 5. 图标库维护与设计规范 (Icons Maintenance)

- **详见规范**：[`docs/ICONS.md`](ICONS.md)
- **设计标准**：24×24 视口、2px stroke、`round/round` 端点、`fill="none"`（遵循 Lucide / Tabler 规范）。
- **新增图标流程**：
  1. 获取标准 24×24 SVG 路径；
  2. 在 `crates/flyclip-ui/src/icon.rs` 的 `enum Icon` 中添加枚举项；
  3. 在 `render()` 中添加 SVG 矢量路径分支；
  4. 在 `from_name()` 中配置多语言语义别名；
  5. 运行 `cargo test -p flyclip-ui` 进行编译和渲染测试。
