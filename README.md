# LiteRightC

轻量级 Windows Terminal 增强小工具：提供**单行纯图标右键菜单**与**鼠标拖拽调整分屏窗格大小**。

## 特性

- **单行纯图标右键菜单**：只在 Windows Terminal 终端内容区接管右键（不影响标签栏和其他软件），不抢焦点，自动适配浅色 / 深色主题：
  - **粘贴**：直接粘贴剪贴板内容（配合 Windows Terminal 选中即复制 `copyOnSelect: true`，菜单不含多余的复制按钮）
  - **左右拆分**：Lucide 风格图标，直接向右复制当前终端，不弹出终端选择菜单
  - **上下拆分**：Lucide 风格图标，直接向下复制当前终端，不弹出终端选择菜单
  - **关闭当前窗格**：Lucide `×` 图标，仅关闭右键所在的当前窗格
  - **更多（`···`）**：预留扩展位，方便后续按需自定义
- **鼠标拖拽分屏边框调整窗格大小**：通过原生 COM UIA3 识别相邻 `TermControl` 窗格边界，悬停出现 `↔` / `↕` 光标与细高亮线，按住左键即可拖动调整分屏比例。
- **极简低占用**：纯 Windows 内置 `.NET Framework 4.x` + WPF 软件渲染 + 原生 COM UIA3，零外部依赖、零 GPU 显存开销。
- **托盘控制**：右下角托盘右键支持启用/暂停、开机自动启动、打开目录和退出；按住 `Shift + 右键` 可临时透传终端原生右键菜单。

## 快速使用

### 1. 配置 Windows Terminal

运行配置脚本（自动备份 `settings.json`，开启选中即复制并添加无冲突快捷键绑定）：

```powershell
powershell -ExecutionPolicy Bypass -File .\install-wt-settings.ps1
```

> 说明：快捷键使用 `f13`–`f15`、`f18`–`f22`（刻意避开了 Windows Terminal 已知无法绑定的 `F16`/`F17`，见 [microsoft/terminal#14907](https://github.com/microsoft/terminal/issues/14907)），不会影响你原有的 `Ctrl+C` / `Ctrl+V` / `Alt+Shift+...` 等快捷键。

### 2. 编译并启动

无需安装 `.NET SDK`，直接使用 Windows 自带 64 位 `csc.exe` 编译：

```powershell
powershell -ExecutionPolicy Bypass -File .\build.ps1 -Run
```

编译后会生成 `LiteRightC.exe` 并自动在后台启动（右下角系统托盘可见图标）。
