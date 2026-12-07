# GPUI 界面开发规范与避坑指南 (GPUI UI Development Guidelines)

这份指南也约定设置窗口的交互和文案。对照 AIToolPlus，在同一组操作中选一个主要动作，使用 `Theme::primary_action` 蓝底、白色文字和图标，悬停使用 `primary_action_hover`。次要操作使用表面色和细边框。不可用操作降低对比度，同时禁用点击和指针反馈。绿色开关表示已开启，红色用于危险操作。按钮使用「动词＋对象」，例如「打开扩展市场」「添加分隔符」「选择 .exe 文件…」。

本文档总结了 FlyClip 在基于 GPUI 构建现代化桌面界面过程中的核心架构设计、通用模式、关键踩坑记录与最佳实践规范。旨在帮助团队成员高效开发稳定、丝滑、无内存泄漏且符合 GPUI 设计哲学的 UI 组件。

---

## 目录
1. [核心渲染与层叠模型（Stacking Context）](#1-核心渲染与层叠模型stacking-context)
2. [ToolTip 悬停提示规范](#2-tooltip-悬停提示规范)
3. [模态弹窗与全局浮层规范（Dialogs & Overlays）](#3-模态弹窗与全局浮层规范dialogs--overlays)
4. [拖拽与列表重排序规范（Drag & Drop）](#4-拖拽与列表重排序规范drag--drop)
5. [输入框与事件循环规范（TextInput & Blink）](#5-输入框与事件循环规范textinput--blink)
6. [主题与多语言国际化规范（Theme & I18n）](#6-主题与多语言国际化规范theme--i18n)
7. [原生系统对话框与防重入崩溃规范（Native Dialogs & Anti-Panic）](#7-原生系统对话框与防重入崩溃规范native-dialogs--anti-panic)
8. [性能与状态更新准则（Performance Checklist）](#8-性能与状态更新准则performance-checklist)

---

## 1. 核心渲染与层叠模型（Stacking Context）

### 1.1 渲染三阶段
GPUI 采用类似现代渲染树的阶段化模型：
1. **`request_layout`**：递归计算所有元素的尺寸与 Flexbox/Yoga 约束。
2. **`prepaint`**：计算元素在视口中的绝对物理/逻辑 Bounds、Hitbox 命中区、注册全局事件与 Tooltip 请求。
3. **`paint`**：执行实际的 GPU 绘图指令提交。

### 1.2 层叠与裁剪（Clip Rect）铁律
> ⚠️ **核心原则**：**GPUI 的子元素绝对无法通过普通 CSS 式的 `position: absolute` 突破父容器的裁剪边界（Clip Rect）与渲染上下文。**

* **典型错误**：在列表项（Card）内部嵌套 `.child(div().absolute().bottom(...))` 来实现弹出菜单或 Tooltip。
  * **后果**：该浮层仍属于该列表项的绘制子树，会被同级其他列表项的边框（`border_1()`）、背景、或列表的 `overflow_y_scroll()` 直接腰斩切断。
* **正确解法**：
  * **Tooltip**：使用 GPUI 引擎内置的顶层绘制通道 `.tooltip(...)`。
  * **模态对话框 / 下拉大菜单**：在根 View（如 `SettingsView` 的 `Render`）的最外层挂载，使用全局绝对覆盖层。

---

## 2. ToolTip 悬停提示规范

### 2.1 规范模式：GPUI 原生 Tooltip
GPUI 引擎在 `window.rs:3068` 实现了专用的 `Root Tooltip Overlay Channel`。所有通过 `.tooltip()` 注册的浮层都会在**全窗口所有元素绘制完成后，在最顶层绘制**，天然免疫边框遮挡与滚动裁剪。

#### 标准实现代码模版：
```rust
/// 1. 定义统一的 Tooltip 视图组件
pub struct SettingsTooltip {
    text: SharedString,
}

impl SettingsTooltip {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl Render for SettingsTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .bg(rgba_const(0x1a1a1cf6))
            .border_1()
            .border_color(rgba_const(0x3b82f666))
            .shadow_lg()
            .text_size(px(11.5))
            .text_color(rgba_const(0xffffffff))
            .whitespace_nowrap()
            .child(self.text.clone())
    }
}

/// 2. 在宿主元素上绑定 Tooltip（必须带 id）
div()
    .id(gpui::SharedString::from(format!("action-btn-{index}")))
    .tooltip(move |_window, cx| {
        let label = i.some_action_name();
        cx.new(|_| SettingsTooltip::new(label)).into()
    })
    .child("🔥")
```

### 2.2 严禁反模式 ❌
1. ❌ **严禁手写绝对定位浮层**：`div().relative().child("按钮").child(div().absolute().bottom(px(32.0)).child("提示"))`。
2. ❌ **严禁手写悬停变量**：在 struct 里维护 `hovering_btn: Option<usize>` 并在 `on_mouse_move` 里更新。
   * **缺陷**：鼠标快速移开时不会触发原元素的事件，导致 `hovering_btn` 永远卡在 `Some(id)`，提示框永久残留无法消失。

---

## 3. 模态弹窗与全局浮层规范（Dialogs & Overlays）

当需要展示确认删除对话框、扩展选项配置面板、或者大图预览时，采用**根层叠遮罩模式**。

### 3.1 遮罩架构
在根组件（如 `SettingsView`）的 `Render` 实现中分层：

```rust
impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let base_ui = div()
            .size_full()
            // ... 正常的侧边栏 + 主内容区
            ;

        // 在最外层根据状态叠加全屏模态
        if let Some(dialog) = &self.install_dialog {
            div()
                .relative()
                .size_full()
                .child(base_ui)
                .child(self.install_dialog_overlay(dialog, cx))
        } else if let Some(index) = self.delete_dialog {
            div()
                .relative()
                .size_full()
                .child(base_ui)
                .child(self.delete_dialog_overlay(index, cx))
        } else {
            div().size_full().child(base_ui)
        }
    }
}
```

### 3.2 阻止事件击穿（Event Occlusion）
模态背景遮罩（Backdrop）必须阻止点击事件穿透到下层 UI：
```rust
div()
    .id("modal-backdrop")
    .absolute()
    .top(px(0.0))
    .left(px(0.0))
    .size_full()
    .bg(rgba_const(0x00000088))
    .flex()
    .items_center()
    .justify_center()
    .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| {
        // 点击遮罩空白处拦截事件，或关闭弹窗
        cx.stop_propagation();
    }))
    .child(
        // 对话框实体容器
        div()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation(); // 避免点击对话框内部关闭自身
            })
            .child(...)
    )
```

---

## 4. 拖拽与列表重排序规范（Drag & Drop）

### 4.1 避坑：Windows 平台 COM/OLE 拖拽重入死锁
* **问题描述**：GPUI 提供的原生 `on_drag` / `drag_over` 接口底层直接对接 Windows OLE `IDropTarget` / `RegisterDragDrop`。
* **严重后果**：在复杂列表或内嵌交互容器中频繁触发 `MouseDown` 时，GPUI Windows 后端会在 `div.rs` 中反复分发 `window.refresh()`，导致 Windows 消息泵与重绘事件风暴死锁，**CPU 瞬间占满单核 100%，整个 Windows 桌面输入卡死崩溃**。

### 4.2 最佳实践：纯指针状态驱动排序（Pure Pointer-State Reorder）
采用零系统 COM 依赖的纯内存视图状态交互，运行速度达原生 120+ FPS 且绝对安全。

#### 核心三步法：
1. **状态定义**：
   ```rust
   pub struct SettingsView {
       pub dragging_extension: Option<usize>, // 当前拖拽的项
       pub drag_hover_index: Option<usize>,   // 鼠标悬停的目标插入位置
   }
   ```
2. **手柄与卡片事件**：
   ```rust
   // 拖拽手柄：按住触发
   div()
       .id("drag-handle")
       .cursor_grab()
       .active(|a| a.cursor_grabbing())
       .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
           this.dragging_extension = Some(index);
           this.drag_hover_index = Some(index);
           cx.notify();
       }))
       .child("⋮⋮")

   // 列表卡片：滑过更新目标高亮
   card_div
       .on_mouse_move(cx.listener(move |this, _, _, cx| {
           if this.dragging_extension.is_some() && this.drag_hover_index != Some(index) {
               this.drag_hover_index = Some(index);
               cx.notify();
           }
       }))
       .when(is_dragging, |s| s.opacity(0.4))
       .when(is_drop_target, |s| s.border_color(t.accent).bg(t.accent_subtle))
   ```
3. **全局/卡片松开提交**：
   在窗口根容器及卡片上挂载 `.on_mouse_up`：
   ```rust
   .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| {
       if let (Some(from), Some(to)) = (this.dragging_extension.take(), this.drag_hover_index.take()) {
           if from != to {
               (this.on_reorder_extension)(from, to, cx);
           }
           cx.notify();
       }
   }))
   ```

---

## 5. 输入框与事件循环规范（TextInput & Blink）

### 5.1 严禁在 `cx.observe` 中执行业务持久化或重载
* **经典严重 Bug**：`TextInput` 内部的光标闪烁定时器每 500ms 会无条件调用 `cx.notify()`。
* **致命后果**：如果外部使用 `cx.observe(&text_input, |this, input, cx| { persist_settings(); })`，就会导致**每 500ms 强制写一次磁盘并重新编译所有扩展**，永无休止，严重消耗磁盘与 CPU。

### 5.2 正确做法：EventEmitter 精确事件通信
1. **定义输入框事件**：
   ```rust
   pub enum TextInputEvent {
       Change(String),
       Escape,
   }
   impl EventEmitter<TextInputEvent> for TextInput {}
   ```
2. **仅在内容真实变化时 Emit**：
   ```rust
   // 当且仅当用户输入修改了 self.content 时：
   cx.emit(TextInputEvent::Change(self.content.clone()));
   ```
3. **外部通过 `cx.subscribe` 监听**：
   ```rust
   cx.subscribe(&input_entity, |this, _input, event: &TextInputEvent, cx| {
       match event {
           TextInputEvent::Change(new_val) => {
               this.save_option(new_val);
               cx.notify();
           }
           TextInputEvent::Escape => {
               // 仅响应退出/取消
           }
       }
   }).detach();
   ```

### 5.3 数据回显：使用 `set_text_silent`
当从外部模型同步数据到已有的 `TextInput` 控件时，必须使用**静默设置方法（`set_text_silent`）**，避免触发自身订阅回调引发递归更新风暴。

---

## 6. 主题与多语言国际化规范（Theme & I18n）

### 6.1 颜色系统
* **常量颜色**：使用 `rgba_const(0xRRGGBBAA)` 宏，零运行时开销。
* **主题色配置**：始终通过 `Theme` 结构体访问语义化颜色，保证深色（Dark）/ 浅色（Light）模式瞬时无缝切换：
  ```rust
  let t = &self.theme;
  div()
      .bg(t.card_bg)
      .border_color(t.card_border)
      .hover(|h| h.border_color(t.card_border_hover))
      .text_color(t.text_primary)
  ```

### 6.2 文本多语言规范（I18n）
* **原则**：UI 界面严禁硬编码中英文单语言字符串。
* **所有文本通过 `I18n` 接口获取**：
  ```rust
  let i = self.i18n;
  div().child(i.t("保存更改", "Save Changes"))
  ```

---

## 7. 原生系统对话框与防重入崩溃规范（Native Dialogs & Anti-Panic）

### 7.1 致命 Bug 复盘：`RefCell already borrowed` 闪退
* **问题现象**：在点击按钮打开 Windows 资源管理器或文件选择器时，程序瞬间崩溃闪退：
  ```text
  thread 'main' panicked at gpui\src\app\async_context.rs:
  RefCell already borrowed
  error: process didn't exit successfully (exit code: 0xc0000409, STATUS_STACK_BUFFER_OVERRUN)
  ```
* **根本原因**：
  在 GPUI 的 UI 事件处理闭包（如 `on_mouse_down`）中**同步调用** Windows 原生模态函数（如 `GetOpenFileNameW` 或 `IFileDialog::Show`）。
  1. Win32 原生模态对话框会在当前函数调用栈内部启动独立的 Windows 内部消息循环（Modal Message Pump）；
  2. 当用户在资源管理器中交互（移动鼠标、重绘、窗口聚焦）时，Windows 消息泵会向 GPUI 主窗口派发重绘/焦点消息；
  3. GPUI 窗口过程收到消息后尝试重新获取 `cx`（`AppContext`）更新状态，但此时外层的点击事件闭包尚未退出（正在阻塞等待用户关闭对话框）；
  4. 触发 Rust `RefCell` 运行时的多重可变借用检查失败，引发致命 Panic。

### 7.2 黄金铁律 ⚠️
> 🚫 **严禁在 GPUI UI 线程上同步打开任何系统级模态对话框！**
> 无论是文件选择（`GetOpenFileName`）、文件夹选择（`SHBrowseForFolder`）还是系统消息框（`MessageBox`），必须通过**后台异步线程（Worker Thread）解耦执行**。

### 7.3 最佳实践与代码范式：`rfd::AsyncFileDialog` + `cx.spawn`

在 `Cargo.toml` 中引入 `rfd = "0.15"`，采用标准的异步调度模式：

```rust
/// 示例：异步浏览并选择 .exe 文件，安全更新应用状态
fn browse_exe_app(&mut self, cx: &mut gpui::Context<AppFrame>) {
    let is_zh = flyclip_ui::Language::from_u8(self.settings.language)
        .is_chinese(flyclip_core::system_is_chinese());

    let title = if is_zh {
        "选择要排除的应用程序 (.exe)"
    } else {
        "Select Application to Exclude (.exe)"
    };

    // 1. 创建异步对话框 Future（rfd 会在独立的后台 Worker 线程中运行 Windows COM 模态窗口）
    let dialog = rfd::AsyncFileDialog::new()
        .set_title(title)
        .add_filter("Executable (*.exe)", &["exe"])
        .pick_file();

    // 2. 降级为弱引用，避免闭包捕获强引用导致内存泄漏或循环引用
    let weak = cx.entity().downgrade();

    // 3. 使用 GPUI cx.spawn 异步调度等待，主 UI 渲染线程 0 阻塞、无消息循环重入
    cx.spawn(async move |_this, cx| {
        if let Some(file) = dialog.await {
            let path = file.path();
            if let Some(file_name) = path.file_name().and_then(|f| f.to_str()) {
                let exe_name = file_name.to_ascii_lowercase();
                // 4. 用户选完文件后，安全调度回主线程更新 UI 与业务模型
                let _ = weak.update(cx, |frame, cx| {
                    frame.add_excluded_app(exe_name, cx);
                });
            }
        }
    })
    .detach();
}
```

### 7.4 为什么优于直接调用 GPUI 内置的 `cx.prompt_for_paths`？
1. **更细粒度的过滤器定制**：`rfd` 支持精确定义扩展名过滤标签（如 `Executable (*.exe)`）与对话框自定义标题；
2. **跨 GPUI 版本高稳定性**：作为专用的 Rust 跨平台文件对话框库，不受 `gpui-ce` 内部 API 变更或版本差异的影响；
3. **零主线程心智负担**：自动管理 Windows STA 线程模型与 COM 生命周期，天然免疫 `RefCell` 重入。

---

## 8. 性能与状态更新准则（Performance Checklist）

| 检查项 | 规范准则 | 违反后果 |
| :--- | :--- | :--- |
| **原生对话框** | 必须使用 `rfd::AsyncFileDialog` + `cx.spawn` 异步调度 | 同步调用导致 `RefCell already borrowed` 致命崩溃 |
| **重绘触发** | 仅在 UI 数据实质变更时调用 `cx.notify()` | 造成全窗口高频无效重绘，增加 GPU/CPU 占用 |
| **事件订阅** | 细粒度使用 `EventEmitter` + `cx.subscribe` | `cx.observe` 易被内部定时器/光标闪烁唤醒引发雪崩 |
| **闭包捕获** | 尽量捕获轻量类型（如 `usize`, `SharedString`），避免捕获整个 View | 增加闭包内存开销及所有权生命周期管理复杂度 |
| **Element ID** | 为每个动态列表项或可交互控件分配稳定且唯一的 `.id("unique-key")` | GPUI 无法正确复用 Hitbox 和布局缓存，可能导致动画/焦点错乱 |
| **异步 IO** | 严禁在 UI 线程（Main/Dispatch Thread）执行耗时文件读写或网络请求 | 阻塞 Windows 消息泵导致界面瞬间掉帧或卡死 |

---

> 💡 **总结**：GPUI 是一个极致高效的原生 UI 框架，遵循**「顶层浮层走 Overlay 通道、状态通信走 EventEmitter、交互动画走纯内存状态、系统模态走后台异步 Future」**的四大核心原则，即可打造出坚如磐石、丝滑流畅的现代桌面应用。
