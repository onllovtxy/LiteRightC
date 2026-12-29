# LiteRightC

使用 **Rust + 纯 Win32 API + COM UIA3 + resvg/tiny-skia** 编写的极致轻量 Windows Terminal 增强工具：提供**单行纯图标右键菜单**与**鼠标拖拽调整分屏窗格大小**，常驻内存仅约 **2 MB**。

## 特性

- **单行纯图标右键菜单**：只在 Windows Terminal 终端内容区接管右键（不影响标签栏和其他软件），不抢焦点，自动适配浅色 / 深色主题：
  - **粘贴**：直接粘贴剪贴板内容（配合 Windows Terminal 选中即复制 `copyOnSelect: true`，菜单不含多余的复制按钮）
  - **左右拆分**：Lucide 风格图标，直接向右复制当前终端，不弹出终端选择菜单
  - **上下拆分**：Lucide 风格图标，直接向下复制当前终端，不弹出终端选择菜单
  - **关闭当前窗格**：Lucide `×` 图标，仅关闭右键所在的当前窗格
  - **更多（`···`）**：预留扩展位，方便后续按需自定义
- **鼠标拖拽分屏边框调整窗格大小**：通过原生 COM UIA3 识别相邻 `TermControl` 窗格边界，悬停出现 `↔` / `↕` 光标与细高亮线，按住左键即可拖动调整分屏比例。
- **极致低占用**：纯 Rust 原生编译 + Win32 `UpdateLayeredWindow` 软件图层渲染，任务管理器内存仅约 **2 MB**，**0 MB** 显存占用，零外部运行时依赖。
- **静默后台运行**：无系统托盘图标打扰；按住 `Shift + 右键` 可临时透传终端原生右键菜单。

## 安装与覆盖更新

运行打包生成的安装程序 `dist\LiteRightC-<version>-x86_64-setup.exe`：
- **记住上次安装位置**：使用固定 `AppId` + `UsePreviousAppDir=yes` + `HKCU\Software\LiteRightC\InstallDir` 双重记录，下次更新自动填充上次选择的安装目录。
- **无痛覆盖安装**：检测到旧版 `LiteRightC.exe` 正在运行时自动提示关闭进程并覆盖替换，同时自动同步开机自启路径。
- **一键初始化终端配置**：安装时可勾选自动配置 Windows Terminal（备份原 `settings.json`，开启 `copyOnSelect: true`、关闭分屏闪烁动画 `disableAnimations: true` 并添加无冲突快捷键）。

## 从源码编译与打包

需要 Rust 工具链（`cargo`），打包安装程序需要 Inno Setup 6：

```powershell
# 编译 Release 并启动
powershell -ExecutionPolicy Bypass -File .\build.ps1 -Run

# 编译并打包安装程序（输出到 dist\LiteRightC-0.1.0-x86_64-setup.exe）
powershell -ExecutionPolicy Bypass -File .\build.ps1 -Package
```

> 说明：快捷键使用 `f13`–`f15`、`f18`–`f22`（刻意避开了 Windows Terminal 已知无法绑定的 `F16`/`F17`，见 [microsoft/terminal#14907](https://github.com/microsoft/terminal/issues/14907)），不会影响原有的 `Ctrl+C` / `Ctrl+V` / `Alt+Shift+...` 等快捷键。
