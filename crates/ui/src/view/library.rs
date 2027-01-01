use super::{
    APP_MARK, Color, DOWN, Dialog, El, Entry, FOLDER, MD_FILE, OPEN_FOLDER, PANEL, PDF_FILE, Paint,
    PathBuf, RIGHT, SCROLL, SEARCH, SETTINGS, State, TextStyle, Tx, col, color, el, icon, row,
    spacer, text, text_input, titlebar,
};
use rune::{SurfaceFit, tok::motion};

fn interactive(base: El, e: &Entry) -> El {
    let path = e.path.clone();
    let item = path.clone();
    let target = path.clone();
    let node = base
        .role("button")
        .label(e.name())
        .focusable(true)
        .drag_payload(path.clone())
        .drag_preview_label(e.name())
        .on_press(move |s: &mut State| s.go(&path))
        .on_secondary_press(move |s: &mut State, pt, tx| {
            s.prompt_at(Dialog::Item(item.clone()), (pt.x, pt.y), tx);
        });
    if e.folder {
        drop_target(node, target)
    } else {
        node
    }
}
fn drop_target(node: El, target: PathBuf) -> El {
    node.on_payload_drop_as(move |s: &mut State, from: &PathBuf, _, _| {
        if let Some(name) = from.file_name() {
            s.move_to(from, &target, &name.to_string_lossy());
        }
    })
}
fn matches_file(e: &Entry, needle: &str) -> bool {
    needle.is_empty()
        || e.name().to_lowercase().contains(needle)
        || (e.folder && e.children.iter().any(|child| matches_file(child, needle)))
}
fn line(s: &State, p: Paint, e: &Entry, depth: f32) -> El {
    let selected = s
        .active
        .map_or(s.prefs.current == e.path, |i| s.tabs[i].path == e.path);
    let mut base = row()
        .w_full()
        .h(32.)
        .pl(7. + depth.min(80.))
        .pr(6.)
        .radius(8.)
        .center_y()
        .fill(p.ink.alpha(if selected { 0.10 } else { 0. }))
        .hover(p.hover);
    if e.folder && !e.children.is_empty() {
        let path = e.path.clone();
        base = base.child(
            p.tool(
                "expand",
                p.lang.t("展开或折叠", "Expand or collapse"),
                if s.expanded.contains(&path) {
                    &DOWN
                } else {
                    &RIGHT
                },
                move |s, _| {
                    if !s.expanded.remove(&path) {
                        s.expanded.insert(path.clone());
                    }
                },
            )
            .size(18., 24.),
        );
    } else {
        base = base.child(el().w(18.));
    }
    let badge = if e.folder {
        icon(&FOLDER, 16.).color(p.ink.alpha(0.84))
    } else if e.is_pdf() {
        icon(&PDF_FILE, 16.).color(pdf_color(p))
    } else {
        icon(&MD_FILE, 16.).color(md_color(p))
    };
    let base = base.child(row().size(18., 18.).center().shrink().child(badge));
    interactive(
        base.child(
            p.label(e.name(), 13.5, if selected { 600. } else { 450. })
                .ml(8.)
                .grow(1.)
                .shrink()
                .min_w(0.)
                .help_when_truncated(e.name()),
        ),
        e,
    )
}
fn rows(mut tree: El, s: &State, p: Paint, e: &Entry, depth: f32, needle: &str) -> El {
    for (i, child) in s.ordered(e).into_iter().enumerate() {
        if !needle.is_empty() && !matches_file(child, needle) {
            continue;
        }
        let mut branch = col()
            .key(format!("branch-{i}"))
            .w_full()
            .child(line(s, p, child, depth));
        if s.expanded.contains(&child.path) {
            branch = rows(branch, s, p, child, depth + 15., needle);
        }
        tree = tree.child(branch);
    }
    tree
}

#[allow(
    clippy::too_many_lines,
    reason = "Keep the declarative component tree in layout order."
)]
pub(super) fn sidebar(s: &State, p: Paint, w: f32, h: f32) -> El {
    let mut panel = col()
        .w((w - 1.).max(0.))
        .h(h)
        .clip_rounded(0.)
        .fill(p.glass);
    let top = row()
        .key("sidebar-toolbar")
        .h(titlebar::HEIGHT)
        .w_full()
        .pl(titlebar::LEFT_INSET)
        .pr(10.)
        .center_y()
        .gap(4.)
        .window_drag()
        .child(icon(&APP_MARK, 19.).color(p.accent))
        .child(
            p.label("Easy MD", 13., 680.)
                .color(p.ink.alpha(0.88))
                .shrink()
                .min_w(0.),
        )
        .child(spacer())
        .child(
            p.tool(
                "add-folder",
                p.lang
                    .t("打开文件夹  Ctrl+Shift+O", "Open Folder  Ctrl+Shift+O"),
                &OPEN_FOLDER,
                |s, _| crate::pick(s, true),
            ),
        )
        .child(p.tool(
            "collapse",
            p.lang.t("收起侧栏", "Hide sidebar"),
            &PANEL,
            |s, _| s.sidebar = false,
        ));
    let mut tree = col()
        .key("tree")
        .w_full()
        .grow(1.)
        .min_h(0.)
        .shrink()
        .px(11.)
        .scroll(SCROLL);
    for (i, path) in s.prefs.pins.iter().enumerate() {
        if let Some(e) = s.entry(path) {
            tree = tree.child(line(s, p, e, 0.).key(format!("pin-{i}")));
        }
    }
    let filter_needle = s.file_query.text.trim().to_lowercase();
    for (i, l) in s.libraries.iter().enumerate() {
        let root = &l.root;
        let path = root.path.clone();
        let toggle = path.clone();
        let menu = path.clone();
        let expanded = s.expanded.contains(&path);
        let header = row()
            .key(format!("root-{i}"))
            .w_full()
            .h(32.)
            .center_y()
            .px(9.)
            .radius(9.)
            .fill(
                p.ink
                    .alpha(if root.path == s.prefs.current && s.active.is_none() {
                        0.085
                    } else {
                        0.03
                    }),
            )
            .hover(p.hover)
            .child(p.label(root.name(), 14., 680.).shrink().min_w(0.))
            .child(
                p.tool(
                    "expand-root",
                    p.lang.t("展开或折叠", "Expand or collapse"),
                    if expanded { &DOWN } else { &RIGHT },
                    move |s, _| {
                        if !s.expanded.remove(&toggle) {
                            s.expanded.insert(toggle.clone());
                        }
                    },
                )
                .size(22., 22.),
            )
            .child(spacer())
            .on_secondary_press(move |s: &mut State, pt, tx| {
                s.prompt_at(Dialog::Root(menu.clone()), (pt.x, pt.y), tx);
            })
            .on_press(move |s: &mut State| s.go(&path));
        let mut group = col()
            .key(format!("library-{i}"))
            .w_full()
            .pb(8.)
            .child(drop_target(header, root.path.clone()));
        if expanded {
            group = rows(group, s, p, root, 0., &filter_needle);
        }
        tree = tree.child(group);
    }
    if s.libraries.is_empty() {
        tree = tree.child(
            col()
                .key("sidebar-empty")
                .w_full()
                .pt(24.)
                .px(8.)
                .gap(10.)
                .center()
                .child(
                    p.label(p.lang.t("尚未打开文件夹", "No folder opened"), 13., 500.)
                        .color(p.muted),
                )
                .child(p.button(
                    "sidebar-open-folder",
                    p.lang.t("打开文件夹…", "Open Folder…"),
                    true,
                    |s, _| {
                        crate::pick(s, true);
                    },
                )),
        );
    }
    panel = panel.child(top);
    panel = panel.child(
        row().w_full().px(11.).py(8.).child(
            row()
                .h(34.)
                .w_full()
                .px(10.)
                .gap(7.)
                .center_y()
                .radius(17.)
                .fill(p.bg.alpha(0.42))
                .border(1., p.line)
                .child(icon(&SEARCH, 15.).color(p.muted))
                .child(
                    text_input(&s.file_query, TextStyle::new(13., 430.).lh(20.))
                        .single_line()
                        .key("sidebar-search")
                        .focus_on_press()
                        .label(p.lang.t("搜索文件", "Filter files"))
                        .placeholder(p.lang.t("搜索文件", "Filter files"), p.muted)
                        .grow(1.)
                        .min_w(0.)
                        .h(30.)
                        .px(0.)
                        .py(5.)
                        .color(p.ink)
                        .fill(p.ink.alpha(0.))
                        .radius(0.)
                        .caret(p.accent, p.accent.alpha(0.23))
                        .on_edit(|s: &mut State| &mut s.file_query),
                ),
        ),
    );
    let body = panel.child(tree).child(
        row().w_full().px(14.).py(10.).child(
            row()
                .key("settings")
                .role("button")
                .label(p.lang.t("设置", "Settings"))
                .focusable(true)
                .center_y()
                .w_full()
                .h(34.)
                .px(10.)
                .gap(10.)
                .radius(9.)
                .hover(p.hover)
                .child(icon(&SETTINGS, 17.).color(p.ink))
                .child(p.label(p.lang.t("设置", "Settings"), 14., 500.))
                .on_press(|s: &mut State, tx: &mut Tx| s.prompt(Dialog::Preferences(0), tx)),
        ),
    );
    row()
        .key("sidebar")
        .size(w, h)
        .child(body)
        .child(el().w(1.).h_full().fill(p.line))
}

fn md_color(p: Paint) -> Color {
    color(if p.dark { "#60a5fa" } else { "#2563eb" })
}

fn pdf_color(p: Paint) -> Color {
    color(if p.dark { "#ff8a7e" } else { "#d14138" })
}

fn paper(s: &State, p: Paint, e: &Entry, width: f32, h: f32) -> El {
    let inset = width * 0.064;
    let mut page = col()
        .size(width, h)
        .radius(11.)
        .fill(p.paper)
        .border(0.8, p.line)
        .shadow(2., 10., Color::BLACK.alpha(0.09))
        .clip_rounded(11.)
        .padding(inset)
        .gap(7.);
    if e.is_pdf() {
        return page
            .center()
            .child(icon(&PDF_FILE, 42.).color(pdf_color(p)))
            .child(p.label("PDF", 15., 720.).color(pdf_color(p)))
            .child(
                p.label(p.lang.t("只读预览", "Read-only"), 12., 460.)
                    .color(p.muted),
            );
    }
    if let Some(path) = e.papers.first()
        && let Some(cover) = s.covers.get(path)
    {
        let size = (width * 0.083).clamp(14., 20.);
        page = page.child(
            text(cover.title.clone())
                .font(TextStyle::new(size, 720.).lh(size * 1.31))
                .color(p.ink)
                .w_full()
                .wrap()
                .max_lines(3),
        );
        if !cover.excerpt.is_empty() {
            let size = (width * 0.052).clamp(10.5, 13.);
            page = page.child(
                text(cover.excerpt.clone())
                    .font(TextStyle::new(size, 420.).lh(size * 1.53))
                    .color(p.ink.alpha(0.82))
                    .w_full()
                    .wrap()
                    .max_lines(if e.folder { 2 } else { 5 }),
            );
        }
        if let Some(img) = s.images.get(path) {
            page = page.child(
                el().w_full()
                    .h(width * 0.49)
                    .clip_rounded(4.)
                    .pixels_fit(img.pixels(), SurfaceFit::Fill),
            );
        }
    }
    page
}

#[allow(
    clippy::too_many_lines,
    reason = "Keep the declarative component tree in layout order."
)]
fn card(s: &State, p: Paint, e: &Entry, width: f32) -> El {
    let h = width * 1.19;
    let open = !s.prefs.no_motion && s.hover.as_ref() == Some(&e.path);
    let lift = if open { width * 0.07 } else { 0. };
    let mut tile = col()
        .size(width, h)
        .hover_scale(if s.prefs.no_motion { 1. } else { 1.012 });
    if e.folder {
        let back = match s.prefs.folder_covers.get(&e.path) {
            Some(crate::state::FolderCover::Tint(index)) => color(match index {
                0 => "#98c4eb",
                1 => "#94d1ba",
                2 => "#f0ce93",
                3 => "#c4b2e7",
                _ => "#efafa1",
            }),
            _ => p.back,
        };
        let tab = h * 0.06;
        tile = tile
            .child(
                el().absolute(0., 0.)
                    .size(width * 0.385, tab * 2.7)
                    .radius(15.)
                    .fill(back),
            )
            .child(
                el().absolute(width * 0.30, tab * 0.53)
                    .size(width * 0.15, tab * 1.6)
                    .rotate(0.63)
                    .radius(5.)
                    .fill(back),
            )
            .child(
                el().absolute(0., tab)
                    .size(width, h - tab)
                    .radius(16.)
                    .fill(back),
            );
        let picture = s.images.get(&e.path);
        let count = if picture.is_some() {
            e.papers.len().max(1)
        } else {
            e.papers.len()
        };
        for i in (0..count).rev() {
            let (dx, dy, angle) = match i {
                2 => (0.058, 0.137, -0.058),
                1 => (0.13, 0.154, 0.04),
                _ => (0.10, 0.185, 0.),
            };
            let sheet = if i == 0 {
                if let Some(image) = picture {
                    el().size(width * 0.80, h * 0.73)
                        .clip_rounded(11.)
                        .pixels_fit(image.pixels(), SurfaceFit::Fill)
                } else {
                    paper(s, p, e, width * 0.80, h * 0.73)
                }
            } else {
                el().size(width * 0.8, h * 0.72)
                    .fill(p.paper)
                    .border(0.7, p.line)
                    .radius(11.)
                    .shadow(1., 6., p.line)
            };
            let mut sheet = sheet
                .key(format!("paper-{i}"))
                .absolute(width * dx, width * dy - lift)
                .rotate(angle);
            if !s.prefs.no_motion {
                sheet = sheet.motion(motion::SNAPPY);
            }
            tile = tile.child(sheet);
        }
        let top = h * 0.54;
        let fill = if p.dark {
            color("#16233a")
        } else {
            color("#f7f7f8")
        };
        let tint = fill.alpha(if s.prefs.solid { 1. } else { 0.72 });
        tile = tile
            .child(
                el().absolute(0., top - tab * 0.75)
                    .size(width * 0.43, tab * 2.0)
                    .radius(14.)
                    .fill(tint),
            )
            .child(
                el().absolute(0., top)
                    .size(width, h - top)
                    .radius(15.)
                    .clip_rounded(15.)
                    .backdrop_blur(if s.prefs.solid { 0. } else { 1.35 })
                    .gradient(tint, fill)
                    .border(0.9, p.line)
                    .shadow(6., 16., Color::BLACK.alpha(0.055)),
            );
        tile = tile.child(
            col()
                .absolute(0., h - 58.)
                .w_full()
                .px(16.)
                .gap(3.)
                .child(
                    p.label(e.name(), 15.5, 650.)
                        .w_full()
                        .help_when_truncated(e.name()),
                )
                .child(
                    p.label(
                        if p.lang.is_en() {
                            let count = e.children.len();
                            format!("{count} {}", if count == 1 { "item" } else { "items" })
                        } else {
                            format!("{} 项", e.children.len())
                        },
                        13.,
                        450.,
                    )
                    .color(p.muted),
                ),
        );
    } else {
        tile = tile
            .child(paper(s, p, e, width, h - 38.))
            .child(p.label(e.name(), 14., 560.).w_full().mt(9.));
    }
    let path = e.path.clone();
    interactive(
        tile.on_hover_change(move |s: &mut State, inside, _| {
            if inside {
                s.hover = Some(path.clone());
            } else if s.hover.as_ref() == Some(&path) {
                s.hover = None;
            }
        }),
        e,
    )
}

fn dashboard_header(s: &State, p: Paint, current: &Entry) -> El {
    let notes = current
        .children
        .iter()
        .filter(|entry| !entry.folder)
        .count();
    let folders = current.children.iter().filter(|entry| entry.folder).count();
    let lang = p.lang;
    let summary = if s.searching {
        let count = s.results.hits.len();
        if lang.is_en() {
            format!("{count} {}", if count == 1 { "result" } else { "results" })
        } else {
            format!("找到 {count} 项结果")
        }
    } else if lang.is_en() {
        let f_unit = if folders == 1 { "folder" } else { "folders" };
        let n_unit = if notes == 1 { "document" } else { "documents" };
        match (folders, notes) {
            (0, n) => format!("{n} {n_unit}"),
            (f, 0) => format!("{f} {f_unit}"),
            (f, n) => format!("{f} {f_unit} · {n} {n_unit}"),
        }
    } else {
        match (folders, notes) {
            (0, n) => format!("{n} 篇文档"),
            (f, 0) => format!("{f} 个文件夹"),
            (f, n) => format!("{f} 个文件夹 · {n} 篇文档"),
        }
    };
    row()
        .key("dashboard-header")
        .w_full()
        .center_y()
        .pb(4.)
        .gap(12.)
        .child(p.label(summary, 13., 480.).color(p.muted))
        .child(spacer())
        .child(p.button(
            "new-dashboard",
            lang.t("新建 Markdown", "New Markdown"),
            true,
            |s, tx| {
                s.prompt(Dialog::New(false), tx);
            },
        ))
}

fn empty_workspace(p: Paint) -> El {
    let l = p.lang;
    col()
        .key("empty-workspace")
        .w_full()
        .grow(1.)
        .min_h(0.)
        .shrink()
        .center()
        .px(32.)
        .gap(14.)
        .child(icon(&OPEN_FOLDER, 52.).color(p.accent))
        .child(p.label(
            l.t("打开一个本地文件夹开始写作", "Open a local folder to start writing"),
            20.,
            660.,
        ))
        .child(
            p.label(
                l.t(
                    "选择本地目录作为 Markdown 工作区，或直接将文件夹拖入窗口。",
                    "Choose a local directory as your Markdown workspace, or drag a folder into this window.",
                ),
                13.5,
                440.,
            )
            .color(p.muted)
            .wrap()
            .max_lines(2),
        )
        .child(
            p.button("open-workspace", l.t("打开文件夹…", "Open Folder…"), true, |s, _| {
                crate::pick(s, true);
            })
            .h(36.)
            .px(18.)
            .radius(10.),
        )
        .child(
            p.label(l.t("快捷键 Ctrl+Shift+O", "Shortcut: Ctrl+Shift+O"), 12., 440.)
                .color(p.muted.alpha(0.8)),
        )
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_lines,
    reason = "Keep gallery layout, card rows, and list rows together."
)]
pub(super) fn gallery(s: &State, p: Paint, width: f32) -> El {
    let Some(current) = s.current() else {
        return empty_workspace(p);
    };
    let mut entries = vec![];
    if s.searching && !s.workspace_query.text.trim().is_empty() {
        for lib in &s.libraries {
            lib.root.collect(&mut entries);
        }
        entries.retain(|e| s.results.hits.contains(&e.path));
    } else {
        entries = s.ordered(current);
    }
    entries.sort_by_key(|e| !s.prefs.pins.contains(&e.path));
    let mut grid = col()
        .key(format!("gallery-{}", current.path.display()))
        .w_full()
        .grow(1.)
        .min_h(0.)
        .shrink()
        .scroll(SCROLL)
        .px(24.)
        .pt(16.)
        .pb(28.);
    let gap = 23.;
    let count = (((width - 48. + gap) / 242.).floor() as usize).max(1);
    let w = ((width - 48. - gap * (count - 1) as f32) / count as f32).max(120.);
    if !entries.is_empty() {
        grid = grid.child(dashboard_header(s, p, current));
    }
    if entries.is_empty() {
        let mut empty = col()
            .key("gallery-empty")
            .w_full()
            .grow(1.)
            .center()
            .gap(15.)
            .child(icon(&FOLDER, 50.).color(p.muted))
            .child(p.label(
                if s.searching && s.results.busy() {
                    p.lang.t("正在搜索…", "Searching…")
                } else if s.searching {
                    p.lang
                        .t("没有匹配的 Markdown 文件", "No matching Markdown files")
                } else {
                    p.lang.t("这个文件夹还是空的", "This folder is empty")
                },
                17.,
                570.,
            ));
        if !s.searching {
            empty = empty.child(p.button(
                "empty-new",
                p.lang.t("新建 Markdown", "New Markdown"),
                true,
                |s, tx| {
                    s.prompt(Dialog::New(false), tx);
                },
            ));
        }
        grid = grid.child(empty);
    } else if s.prefs.list || s.searching {
        let render_list_item = |i: usize, e: &Entry| {
            let detail = if s.searching {
                e.path.display().to_string()
            } else if e.folder {
                if p.lang.is_en() {
                    let count = e.children.len();
                    format!("{count} {}", if count == 1 { "item" } else { "items" })
                } else {
                    format!("{} 项", e.children.len())
                }
            } else if e.is_pdf() {
                p.lang.t("PDF · 只读", "PDF · Read-only").into()
            } else {
                "Markdown".into()
            };
            line(s, p, e, 0.)
                .key(format!("item-{i}"))
                .h(42.)
                .child(p.label(detail, 12., 400.).color(p.muted).shrink().min_w(0.))
        };
        if s.searching {
            for (i, e) in entries.iter().enumerate() {
                grid = grid.child(render_list_item(i, e));
            }
        } else {
            let (folders, files): (Vec<_>, Vec<_>) =
                entries.into_iter().partition(|entry| entry.folder);
            let folder_count = folders.len();
            for (i, e) in folders.iter().enumerate() {
                grid = grid.child(render_list_item(i, e));
            }
            if !folders.is_empty() && !files.is_empty() {
                grid = grid.child(
                    el().key("gallery-divider")
                        .w_full()
                        .h(1.)
                        .my(8.)
                        .fill(p.line),
                );
            }
            for (i, e) in files.iter().enumerate() {
                grid = grid.child(render_list_item(folder_count + i, e));
            }
        }
    } else {
        grid = grid.gap(gap);
        let (folders, files): (Vec<_>, Vec<_>) =
            entries.into_iter().partition(|entry| entry.folder);
        let folder_count = folders.len();
        for (n, chunk) in folders.chunks(count).enumerate() {
            let mut strip = row().key(format!("folder-row-{n}")).w_full().gap(gap);
            for (i, e) in chunk.iter().enumerate() {
                strip = strip.child(card(s, p, e, w).key(format!("card-{}", n * count + i)));
            }
            grid = grid.child(strip);
        }
        if !folders.is_empty() && !files.is_empty() {
            grid = grid.child(
                el().key("gallery-divider")
                    .w_full()
                    .h(1.)
                    .my(2.)
                    .fill(p.line),
            );
        }
        for (n, chunk) in files.chunks(count).enumerate() {
            let mut strip = row().key(format!("file-row-{n}")).w_full().gap(gap);
            for (i, e) in chunk.iter().enumerate() {
                strip = strip
                    .child(card(s, p, e, w).key(format!("card-{}", folder_count + n * count + i)));
            }
            grid = grid.child(strip);
        }
    }
    grid
}
