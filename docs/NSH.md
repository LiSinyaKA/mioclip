# MioClip

Windows 版 NSH 0.9.0 桌面界面，与 GPUI 版共用 `mioclip-runtime` 的取词、匹配和动作执行代码。

在仓库根目录运行 `nsh check` 和 `nsh package --target windows`。解压 `.nsh/out/MioClip.zip` 后，保留 EXE 旁边的 `nsh` 资源目录。

MioClip 默认开启自动划词。安装版和便携版共用 `%LOCALAPPDATA%\com.unifan.mioclip\`。只运行信任的扩展。

## 配置与同步边界

- `settings.json` 保存可同步偏好，包括自动划词、长按及其时长、工具条偏移、扩展排序、禁用列表、图标、主题、语言、强调色和窗口材质。
- `locals.json` 保存本机偏好，包括启动选项、快捷键、剪贴板回退、应用及网址规则、更新来源、扩展来源和全部扩展参数。该文件可能含明文密钥，不应上传或分享。
- 新字段默认只保存在本机。需要跨设备共享时，在 `mioclip-runtime/src/settings.rs` 的 `Settings::shared` 中明确登记并补充测试。同步导出调用 `Settings::sync_value()`，不要直接序列化完整运行状态或上传整个配置目录。
- 读取时按照相同的字段归属过滤两个文件。只修改本机偏好时，不重写内容未变的 `settings.json`。

## 扩展操作

- 从扩展中心展开「说明与设置」，修改参数后点击「保存设置」。暂不支持编辑密钥。
- 清空搜索后拖动扩展左侧的手柄调整顺序。工具条按当前选区匹配可用动作。已知图标使用嵌入式 SVG，未映射的图标回退到动作名称。
- 点回原窗口空白处或滚动可收起工具条。没有空闲计时器。

## 本地验证

在仓库根目录运行 `nsh check` 和 `nsh test tests/Updater.test.tsx`。使用 `nsh run` 启动 MioClip，按当前 Windows 用户的正式配置运行。
