# Easy MD

English | [简体中文](README_zh.md)

A fast, native desktop Markdown editor built with Rust and [Rune](https://github.com/anomalyco/rune). Easy MD works directly on your local folders, supporting UTF-8 Markdown editing, live preview, built-in document themes, and read-only PDF viewing.

![Easy MD demo showing how to open a local note, add a Markdown task, preview the note, switch themes, and browse a PDF](docs/images/easy-md-demo-en.gif)

## Features

- **Local-First Workspace**: Open any local folder directly with no database lock-in. On first launch without a workspace, Easy MD prompts you to pick a folder (or drag a folder into the window / press `Ctrl+Shift+O`) instead of seeding sample files.
- **Bilingual Interface**: Full **English** and **Simplified Chinese** UI with automatic OS language detection and instant live switching in **Preferences → General → Language**.
- **Edit, Source & Preview Modes**: Click any block to edit inline, switch between Edit, Source, and Preview modes, and use `/` slash commands for headings, lists, tasks, quotes, code blocks, tables, math (`LaTeX`), and `Mermaid` flowcharts.
- **Markdown Themes & Export Sync**: 6 built-in reading themes (**Paper**, **Warm**, **Night**, **Sage**, **GitHub**, **Slate**) plus **Follow UI**, switchable from the editor footer or Preferences and automatically synced to HTML, Print HTML, and PDF exports.
- **Typography Controls**: Choose font family and font size (`12 px – 32 px`) with a live preview in **Preferences → Editor**, or quickly adjust font size with the `A−` / `A+` controls in the editor footer.
- **Outline Minimap & Pinned Outline**: A slim floating heading rail tracks your scroll position on the right, expands on hover, and can be pinned as a side panel.
- **Dedicated Search**: Separate sidebar file filtering, workspace search (`Ctrl+K` / `Ctrl+J`), and in-document Find & Replace (`Ctrl+F`) with case sensitivity (`Aa`), whole word (`ab`), regex (`.*`), and live match counter.
- **Tab Management**: Scrollable tab strip with right-click context menu (**Close Tab**, **Close Tabs to the Right**, **Close Other Tabs**, **Reveal in File Explorer**, **Copy Path**, **Open in New Window**).
- **Platform-Native Window Chrome**: Windows caption buttons on the top-right; macOS traffic lights on the top-left.
- **PDF Read-Only Preview (Windows)**: Open `.pdf` files directly in a read-only tab with page navigation, zoom, Fit Width / Fit Page, and drag-to-pan.

## Quick Start

Requires a recent stable Rust toolchain. The first build needs network access for Git and crates.io; on Windows, MSVC build tools and the Windows SDK are required.

```powershell
cargo run --locked -p easy-md
```

You can also pass a local folder, Markdown file, or PDF file on startup:

```powershell
cargo run --locked -p easy-md -- "D:\Notes"
```

Settings are stored in `%LOCALAPPDATA%\EasyMD` by default on Windows. Set the `EASY_MD_HOME` environment variable to customize the config directory.

App icons live in `crates/ui/assets/app-icon.svg`, `crates/ui/assets/app-icon.png`, and `crates/app/assets/easy-md.ico` (automatically embedded into `easy-md.exe` on Windows via `crates/app/build.rs`).

## Workspace & Organization

![Markdown Workspace](docs/images/main_en.png)

- Click the folder icon in the sidebar or press `Ctrl+Shift+O` to open a local folder. Right-click a workspace header to remove it from the sidebar while keeping local files intact (at least one workspace must remain when multiple are added).
- Click `+` in the toolbar to create a new Markdown file or folder. Switch between card and list views anytime.
- Right-click any card or sidebar item to pin, rename, move, set a folder cover (tint or local image), or move to Trash.
- Drag and drop cards onto folders or the sidebar to move items. Press `Ctrl+Z` in folder view to undo the last move or rename.
- Open the `…` menu for default/per-folder sorting, rescanning, recent files, and the workspace Trash (`.notes-trash`).
- Supports `.md`, `.markdown`, and `.pdf`. Dotfiles, symlinks, and `*.assets` folders are skipped during scanning.

## PDF Read-Only Preview (Windows)

![File Tree and PDF Preview](docs/images/pdf-preview.png)

Click any PDF item in the sidebar, press `Ctrl+O`, or drag a `.pdf` file into the window to open it in a read-only tab powered by the built-in Windows PDF engine.

- Use the footer controls or `Page Up` / `Page Down` to navigate pages, and `Home` / `End` to jump to the first or last page.
- Supports Fit Page, Fit Width, zoom (`Ctrl+−`, `Ctrl+0`, `Ctrl++`), and drag-to-pan when zoomed in.
- Per-tab page number and zoom level are preserved across tab switches. Use **More → Reload PDF** after external updates.

## Editing, Themes & Export

![Markdown Editor](docs/images/editor_en.png)

- Auto-save runs in the background after ~1.2s of inactivity. If the file changes on disk externally, Easy MD keeps your draft and prompts you to Save As (`Ctrl+Shift+S`).
- Drag images into the editor to copy them into the adjacent `media.assets` folder and insert relative Markdown links. Moving a Markdown file automatically rebases its relative image links; unused assets can be cleaned up via **More → Manage Assets**.
- **Export HTML / Print HTML / PDF**: Export self-contained HTML (with local images inlined as data URIs) or A4 PDF via Windows WebView2 (`Microsoft Edge WebView2 Runtime` required), styled with your active Markdown theme and typography settings.
- Custom palette and typography overrides can also be configured via `theme.json`; see [UI Tokens](docs/UI_TOKENS.md).

## Keyboard Shortcuts

| Shortcut (Windows) | Action |
| --- | --- |
| `Ctrl+N` / `Ctrl+Shift+N` | New Markdown file / New folder |
| `Ctrl+O` / `Ctrl+Shift+O` | Open file / Open folder |
| `Ctrl+K` / `Ctrl+J` | Search workspace folders, titles, and content |
| `Ctrl+F` | Find & replace in active document (or search workspace) |
| `Ctrl+S` / `Ctrl+Shift+S` | Save / Save As |
| `Ctrl+E` | Toggle Edit / Source mode |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / Previous tab |
| `Ctrl+B` / `Ctrl+I` | Bold / Italic |
| `Ctrl+Z` / `Ctrl+Y` | Undo / Redo |
| `Ctrl+1` / `Ctrl+W` | Toggle sidebar / Close current tab |

## Packaging Installers

[Packager.toml](Packager.toml) uses `cargo-packager` (Tauri's standalone bundler) to build native installers for Windows (NSIS `.exe` / WiX `.msi`), macOS (`.app` / `.dmg`), and Linux, with `.md` / `.markdown` file associations preconfigured:

```powershell
cargo install cargo-packager --locked
cargo packager --release --formats nsis
```

## Development

```powershell
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

[Architecture](docs/ARCHITECTURE.md) · [Implementation Plan](docs/IMPLEMENTATION_PLAN.md) · [Status & Limitations](docs/STATUS.md)
