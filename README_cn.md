# Easy MD

[English](README.md) | 简体中文

使用 Rust 和 [Rune](https://github.com/anomalyco/rune) 构建的轻量级原生桌面 Markdown 编辑器。直接基于本地文件夹工作，支持 UTF-8 Markdown 编辑、实时预览、多套文档主题以及只读 PDF 预览。

![Easy MD 功能演示：浏览本地笔记、编辑和预览 Markdown、切换阅读主题、翻阅 PDF](docs/images/easy-md-demo.gif)

## 核心特性

- **本地优先工作区**：直接读写本地目录，无需导入或绑定专有数据库。首次启动且未指定目录时，不生成默认示例文件，而是弹出欢迎引导让用户选择本地文件夹（也支持直接拖入文件夹或按 `Ctrl+Shift+O`）。
- **中英文双语界面**：完整支持**简体中文**与 **English**，支持自动跟随系统语言，并在「设置 → 通用 → 语言」中即时切换，无需重启。
- **编辑 / 源码 / 预览三模式**：支持块级实时编辑、纯源码编辑与阅读预览；输入 `/` 可唤出快捷命令菜单（标题、列表、待办、引用、代码块、表格、`LaTeX` 公式、`Mermaid` 流程图）。
- **内置多套 Markdown 文档主题 + 导出同步**：内置 **白纸、暖纸、夜读、护眼绿、GitHub、柔灰暗** 6 套阅读主题与**随界面**模式，可在编辑区底栏快速切换，并自动同步到 HTML、打印版与 PDF 导出。
- **阅读字体与字号调节**：在「设置 → 编辑器」中自由选择字体与字号（`12 px – 32 px`）并实时预览效果，同时在编辑区底栏提供快捷减小 / 增大字号按钮。
- **文章大纲缩略图与固定面板**：右侧提供跟随滚动高亮的极简大纲刻度，悬停展开目录卡片，支持一键钉住为侧边大纲面板。
- **独立搜索与文件内查找替换**：左侧边栏专注文件名过滤，右上角提供独立的文件内查找与替换栏（支持区分大小写 `Aa`、全字匹配 `ab`、正则表达式 `.*` 与实时匹配计数），以及跨工作区全文搜索（`Ctrl+K` / `Ctrl+J`）。
- **标签页增强**：支持横向滚动条与标签页右键菜单（关闭标签页、关闭右侧标签页、关闭其他标签页、在资源管理器显示、复制路径、在新窗口打开）。
- **原生窗口控制**：Windows 下采用右上角最小化 / 最大化 / 关闭按钮，macOS 下采用左上角交通灯按钮。
- **PDF 只读预览（Windows）**：与 Markdown 编辑区保持一致的居中卡片与底栏风格，支持翻页、缩放、整页 / 适宽及拖拽浏览。

## 快速启动

在项目根目录使用近期稳定版 Rust 运行。首次构建需要 Git 和 crates.io 网络访问，Windows 需要 MSVC 构建工具与 Windows SDK。

```powershell
cargo run --locked -p easy-md
```

也可以直接传入本地目录、Markdown 文件或 PDF 文件：

```powershell
cargo run --locked -p easy-md -- "D:\Notes"
```

Windows 默认将配置保存在 `%LOCALAPPDATA%\EasyMD`，可通过环境变量 `EASY_MD_HOME` 自定义配置目录。

应用图标资源位于 `crates/ui/assets/app-icon.svg`、`crates/ui/assets/app-icon.png` 与 `crates/app/assets/easy-md.ico`（Windows 构建时会通过 `crates/app/build.rs` 自动将图标和版本信息嵌入 `easy-md.exe`）。

## 管理工作区与文件

![Markdown 文件工作区](docs/images/main_cn.png)

- 点击左上角打开文件夹图标或按 `Ctrl+Shift+O` 添加本地目录。右键工作区名称可从侧栏移除并保留本地文件（存在多个工作区时至少保留一个）。
- 点击工具栏 `+` 新建 Markdown 文件或文件夹，支持卡片视图与列表视图随时切换。
- 右键卡片或侧栏项目可置顶、重命名、移动、设置文件夹封面（配色或本地图片）以及移入回收站。
- 支持拖拽卡片到目标文件夹或侧栏移动项目；在文件夹页面按 `Ctrl+Z` 可撤销本次会话中的移动或重命名。
- 通过 `…` 更多菜单可设置默认排序、当前文件夹排序、重新扫描、查看最近打开的文件以及进入库内回收站（`.notes-trash`）。
- 支持 `.md`、`.markdown` 与 `.pdf`，扫描会自动跳过隐藏文件（`.` 开头）、符号链接及 `.assets` 资源目录。

## PDF 只读预览（Windows）

![文件树与 PDF 只读预览](docs/images/pdf-preview.png)

点击侧栏中的 PDF 文件、按 `Ctrl+O` 或直接拖入 `.pdf` 文件，即可在中央编辑区打开只读预览标签页（基于 Windows 内置 PDF 引擎按页渲染）。

- 使用底栏按钮或 `Page Up` / `Page Down` 翻页，`Home` / `End` 跳转到首页或末页。
- 支持整页、适宽、缩放（`Ctrl+−`、`Ctrl+0`、`Ctrl++`）及放大后拖拽页面；切换标签页会自动保留页码和缩放比例。
- 文件在外部被更新后，可通过「更多 → 重新加载 PDF」刷新。

## 编辑、主题与导出

![Markdown 编辑区](docs/images/editor.png)

- 停止输入约 1.2 秒后在后台自动保存；若磁盘文件被外部修改，应用会保留当前草稿并提示使用 `Ctrl+Shift+S` 另存为。
- 将图片拖入编辑区会自动复制到 Markdown 文件旁的 `media.assets` 目录并插入相对链接；移动 Markdown 文件时自动修正本地图片相对路径；可通过「更多 → 资源管理」清理未使用图片。
- **导出 HTML / 打印版 / PDF**：支持导出自包含 HTML（本地图片自动内嵌为 data URI）以及通过 Windows WebView2 导出 A4 PDF（需要 Microsoft Edge WebView2 Runtime），导出样式与当前 Markdown 文档主题和字体设置保持同步。
- 如需自定义调色板或字号，可编辑配置目录下的 `theme.json`，详见 [主题配置](docs/UI_TOKENS.md)。

## 快捷键

| Windows 快捷键 | 操作 |
| --- | --- |
| `Ctrl+N` / `Ctrl+Shift+N` | 新建 Markdown 文件 / 新建文件夹 |
| `Ctrl+O` / `Ctrl+Shift+O` | 打开文件 / 打开文件夹 |
| `Ctrl+K` / `Ctrl+J` | 跨工作区搜索文件夹、标题与正文 |
| `Ctrl+F` | 当前文档查找与替换（或搜索工作区） |
| `Ctrl+S` / `Ctrl+Shift+S` | 保存 / 另存为 |
| `Ctrl+E` | 切换编辑模式与源码模式 |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | 下一个 / 上一个标签页 |
| `Ctrl+B` / `Ctrl+I` | 加粗 / 斜体 |
| `Ctrl+Z` / `Ctrl+Y` | 撤销 / 重做 |
| `Ctrl+1` / `Ctrl+W` | 显示或隐藏侧栏 / 关闭当前标签页 |

## 打包安装程序

项目根目录已提供 [Packager.toml](Packager.toml)（基于 Tauri 底层打包引擎 `cargo-packager`），支持直接构建 Windows NSIS（`.exe`）/ WiX（`.msi`）、macOS（`.app` / `.dmg`）和 Linux 安装包，并自动注册 `.md` / `.markdown` 文件关联：

```powershell
cargo install cargo-packager --locked
cargo packager --release --formats nsis
```

## 开发与测试

```powershell
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

[架构设计](docs/ARCHITECTURE.md) · [实施计划](docs/IMPLEMENTATION_PLAN.md) · [验收与限制](docs/STATUS.md)
