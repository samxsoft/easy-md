use super::icons::{DOWN, OPEN_FOLDER, RIGHT, UP};
use super::{
    CLOSE, Color, Dialog, El, Paint, SCROLL, State, TextStyle, Tx, col, color, el, icon, row,
    spacer, text_input,
};
use crate::state::FolderCover;
use rune::{SystemMaterial, TextEdit, Transition};

fn field(edit: &TextEdit, p: Paint, key: &str, caption: &str) -> El {
    text_input(edit, TextStyle::new(14., 450.).lh(22.))
        .single_line()
        .key(key.to_owned())
        .label(caption.to_owned())
        .placeholder(caption.to_owned(), p.muted)
        .px(10.)
        .py(6.)
        .h(34.)
        .grow(1.)
        .shrink()
        .min_w(0.)
        .color(p.ink)
        .fill(p.hover)
        .radius(9.)
        .caret(p.accent, p.accent.alpha(0.23))
}

fn find_field(edit: &TextEdit, p: Paint, key: &str, caption: &str) -> El {
    text_input(edit, TextStyle::new(14., 430.).lh(22.))
        .single_line()
        .key(key.to_owned())
        .focus_on_press()
        .label(caption.to_owned())
        .placeholder(caption.to_owned(), p.muted)
        .px(10.)
        .py(5.)
        .h(34.)
        .grow(1.)
        .shrink()
        .min_w(0.)
        .color(p.ink)
        .fill(p.page)
        .radius(10.)
        .border(1., p.line)
        .caret(p.accent, p.accent.alpha(0.23))
}

fn find_option(p: Paint, key: &str, label: &str, on: bool, action: fn(&mut State)) -> El {
    row()
        .key(key.to_owned())
        .role("button")
        .label(label.to_owned())
        .help(label.to_owned())
        .focusable(true)
        .h(32.)
        .min_w(30.)
        .px(6.)
        .center()
        .radius(8.)
        .fill(if on {
            p.accent.alpha(0.15)
        } else {
            p.ink.alpha(0.)
        })
        .hover(p.hover)
        .child(
            p.label(label, 13., 560.)
                .color(if on { p.accent } else { p.muted }),
        )
        .on_press(move |s: &mut State, _tx: &mut Tx| action(s))
}

fn find_input(s: &State, p: Paint) -> El {
    let l = p.lang;
    let mut shell = row()
        .key("find-input-shell")
        .h(36.)
        .grow(1.)
        .shrink()
        .min_w(0.)
        .pr(3.)
        .center_y()
        .radius(10.)
        .fill(p.page)
        .border(1., p.accent.alpha(0.65))
        .child(
            text_input(&s.query, TextStyle::new(14., 430.).lh(22.))
                .single_line()
                .key("query")
                .focus_on_press()
                .autofocus()
                .label(l.t("查找", "Find"))
                .placeholder(l.t("查找", "Find"), p.muted)
                .px(10.)
                .py(5.)
                .h(32.)
                .grow(1.)
                .shrink()
                .min_w(0.)
                .color(p.ink)
                .caret(p.accent, p.accent.alpha(0.23))
                .on_edit(|s: &mut State| &mut s.query)
                .on_submit(|s: &mut State, _| s.find(false)),
        );
    if let Some((current, total)) = s.find_status() {
        let counter = if total == 0 {
            l.t("无匹配", "No matches").to_owned()
        } else {
            format!("{current}/{total}")
        };
        shell = shell.child(
            p.label(counter, 11.5, 500.)
                .color(if total == 0 {
                    color("#f87171")
                } else {
                    p.muted
                })
                .px(4.),
        );
    }
    shell
        .child(find_option(
            p,
            "find-case",
            "Aa",
            s.find_case_sensitive,
            State::toggle_find_case,
        ))
        .child(find_option(
            p,
            "find-word",
            "ab",
            s.find_whole_word,
            State::toggle_find_word,
        ))
        .child(find_option(
            p,
            "find-regex",
            ".*",
            s.find_regular_expression,
            State::toggle_find_regex,
        ))
}

fn find_replace_row(s: &State, p: Paint) -> El {
    let l = p.lang;
    row()
        .key("find-replace-row")
        .w_full()
        .h(44.)
        .pl(45.)
        .pr(9.)
        .gap(6.)
        .center_y()
        .child(
            find_field(
                &s.replacement,
                p,
                "replacement",
                l.t("替换为", "Replace with"),
            )
            .on_edit(|s: &mut State| &mut s.replacement)
            .on_submit(|s: &mut State, _| s.replace_current()),
        )
        .child(
            p.button("replace-one", l.t("替换", "Replace"), false, |s, _| {
                s.replace_current();
            })
            .h(32.)
            .radius(9.),
        )
        .child(
            p.button(
                "replace-all",
                l.t("全部替换", "Replace All"),
                false,
                |s, _| {
                    s.find(true);
                },
            )
            .h(32.)
            .radius(9.),
        )
}

pub(super) fn workspace_search(s: &State, p: Paint) -> El {
    let l = p.lang;
    let input = row()
        .key("workspace-search-shell")
        .h(38.)
        .grow(1.)
        .shrink()
        .min_w(0.)
        .center_y()
        .radius(13.)
        .fill(p.page)
        .border(1., p.accent.alpha(0.72))
        .child(
            text_input(&s.workspace_query, TextStyle::new(14., 430.).lh(22.))
                .single_line()
                .key("query")
                .focus_on_press()
                .autofocus()
                .label(l.t("搜索工作区", "Search workspace"))
                .placeholder(
                    l.t("搜索分类、标题或正文", "Search folders, titles, or content"),
                    p.muted,
                )
                .px(10.)
                .py(5.)
                .h(32.)
                .grow(1.)
                .shrink()
                .min_w(0.)
                .color(p.ink)
                .caret(p.accent, p.accent.alpha(0.23))
                .on_edit(|s: &mut State| &mut s.workspace_query),
        );
    row()
        .key("find-bar")
        .w_full()
        .h(48.)
        .px(9.)
        .gap(6.)
        .center_y()
        .radius(14.)
        .fill(p.page.alpha(0.96))
        .border(1., p.line)
        .shadow(3., 15., p.line)
        .clip_rounded(14.)
        .raise()
        .transition(Transition::none())
        .child(input)
        .child(p.tool(
            "close-search",
            l.t("关闭搜索", "Close search"),
            &CLOSE,
            State::search,
        ))
}

pub(super) fn search(s: &State, p: Paint) -> El {
    let l = p.lang;
    let top = row()
        .key("find-bar-top")
        .w_full()
        .h(48.)
        .px(9.)
        .gap(4.)
        .center_y()
        .child(p.tool(
            "find-replace-toggle",
            if s.find_replace_open {
                l.t("收起替换", "Hide replace")
            } else {
                l.t("展开替换", "Show replace")
            },
            if s.find_replace_open { &DOWN } else { &RIGHT },
            |s, _| s.toggle_find_replace(),
        ))
        .child(find_input(s, p))
        .child(p.tool(
            "find-previous",
            l.t("上一处", "Previous match"),
            &UP,
            |s, _| {
                s.find_previous();
            },
        ))
        .child(p.tool(
            "find-next",
            l.t("下一处", "Next match"),
            &DOWN,
            |s, _| {
                s.find(false);
            },
        ))
        .child(p.tool(
            "close-search",
            l.t("关闭查找", "Close find"),
            &CLOSE,
            State::search,
        ));
    let mut bar = col()
        .key("find-bar")
        .w_full()
        .h(if s.find_replace_open { 92. } else { 48. })
        .radius(12.)
        .fill(p.paper.alpha(0.98))
        .border(1., p.line)
        .shadow(4., 18., Color::BLACK.alpha(0.18))
        .clip_rounded(12.)
        .raise()
        .transition(Transition::none())
        .child(top);
    if s.find_replace_open {
        bar = bar.child(find_replace_row(s, p));
    }
    bar
}
fn option(p: Paint, key: &str, title: &str, f: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    row()
        .key(key.to_owned())
        .role("button")
        .label(title.to_owned())
        .w_full()
        .px(10.)
        .h(36.)
        .center_y()
        .radius(8.)
        .hover(p.hover)
        .focusable(true)
        .child(p.label(title, 14., 490.).shrink().min_w(0.))
        .on_press(f)
}
fn appearance_preferences(s: &State, p: Paint, mut body: El) -> El {
    let l = p.lang;
    let ui_items = vec![
        ("系统", l.t("系统", "System")),
        ("浅色", l.t("浅色", "Light")),
        ("深色", l.t("深色", "Dark")),
    ];
    let doc_items: Vec<(&str, &str)> = (0_u8..=6)
        .map(|id| (easy_md_theme::DocTheme::label(id), l.doc_theme_label(id)))
        .collect();
    for (is_ui, label, items, mode) in [
        (true, l.t("界面", "Interface"), ui_items, s.prefs.ui),
        (false, l.t("文档", "Document"), doc_items, s.prefs.paper),
    ] {
        let mut line = row()
            .center_y()
            .gap(3.)
            .py(6.)
            .child(p.label(label, 14., 560.))
            .child(spacer());
        for (idx, (key, name)) in (0u8..).zip(items) {
            line = line.child(p.button(key, name, mode == idx, move |s, _| {
                if is_ui {
                    s.prefs.ui = idx;
                } else {
                    s.prefs.paper = idx;
                }
                s.persist();
            }));
        }
        body = body.child(line);
    }
    body.child(option(
        p,
        "solid",
        if s.prefs.solid {
            l.t("✓  降低透明度", "✓  Reduce transparency")
        } else {
            l.t("降低透明度", "Reduce transparency")
        },
        |s, _| {
            s.prefs.solid = !s.prefs.solid;
            s.persist();
        },
    ))
    .child(option(
        p,
        "motion",
        if s.prefs.no_motion {
            l.t("✓  减少动态效果", "✓  Reduce motion")
        } else {
            l.t("减少动态效果", "Reduce motion")
        },
        |s, _| {
            s.prefs.no_motion = !s.prefs.no_motion;
            s.persist();
        },
    ))
    .child(option(
        p,
        "theme-dir",
        l.t("打开主题目录", "Open theme folder"),
        |s, tx| {
            if let Err(e) = tx.open_path(&s.home) {
                s.message = e.to_string();
            }
        },
    ))
    .child(option(
        p,
        "reload-theme",
        l.t("重新加载 theme.json", "Reload theme.json"),
        |s, _| {
            s.message.clear();
            s.theme();
            s.dialog = None;
        },
    ))
}

fn toggle(p: Paint, key: &str, on: bool, action: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let knob = el().size(20., 20.).radius(10.).fill(Color::WHITE);
    let mut track = row()
        .key(key.to_owned())
        .role("switch")
        .label(if on {
            p.lang.t("已开启", "On")
        } else {
            p.lang.t("已关闭", "Off")
        })
        .focusable(true)
        .size(44., 26.)
        .center_y()
        .px(3.)
        .gap(0.)
        .radius(13.)
        .fill(if on { p.accent } else { p.ink.alpha(0.18) })
        .on_press(action);
    if on {
        track = track.child(spacer()).child(knob);
    } else {
        track = track.child(knob).child(spacer());
    }
    track
}

fn preference_row(
    _s: &State,
    p: Paint,
    key: &str,
    title: &str,
    description: Option<&str>,
    on: bool,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let mut copy = col()
        .grow(1.)
        .shrink()
        .min_w(0.)
        .gap(2.)
        .child(p.label(title, 14., 500.));
    if let Some(description) = description {
        copy = copy.child(
            p.label(description, 12., 430.)
                .color(p.muted)
                .wrap()
                .max_lines(2),
        );
    }
    row()
        .key(key.to_owned())
        .w_full()
        .min_h(if description.is_some() { 58. } else { 48. })
        .px(20.)
        .py(10.)
        .center_y()
        .gap(16.)
        .child(copy)
        .child(toggle(p, &format!("{key}-toggle"), on, action))
}

fn preference_group(p: Paint, title: &str, body: El) -> El {
    col()
        .w_full()
        .gap(0.)
        .child(p.label(title, 13., 620.).color(p.muted).px(2.).pb(8.))
        .child(
            col()
                .w_full()
                .radius(15.)
                .border(1., p.line)
                .fill(p.ink.alpha(0.035))
                .clip_rounded(15.)
                .child(body),
        )
}

fn segmented_preference(
    p: Paint,
    title: &str,
    description: Option<&str>,
    items: &[(&str, &str)],
    active: u8,
    action: impl Fn(&mut State, u8) + Clone + 'static,
) -> El {
    let mut copy = col()
        .grow(1.)
        .shrink()
        .min_w(0.)
        .gap(2.)
        .child(p.label(title, 14., 500.));
    if let Some(description) = description {
        copy = copy.child(
            p.label(description, 12., 430.)
                .color(p.muted)
                .wrap()
                .max_lines(2),
        );
    }
    let mut controls = row().gap(2.).shrink();
    for (idx, (key, label)) in (0_u8..).zip(items.iter().copied()) {
        let set = action.clone();
        controls = controls.child(p.button(key, label, active == idx, move |s, _| set(s, idx)));
    }
    row()
        .w_full()
        .min_h(if description.is_some() { 58. } else { 48. })
        .px(20.)
        .py(10.)
        .center_y()
        .gap(16.)
        .child(copy)
        .child(controls)
}

#[allow(
    clippy::too_many_lines,
    reason = "Keep the declarative general preference controls together."
)]
fn general_preferences(s: &State, p: Paint) -> El {
    let l = p.lang;
    let startup = segmented_preference(
        p,
        l.t("Easy MD 启动时", "On startup"),
        None,
        &[
            (
                "恢复上次打开的文件和文件夹",
                l.t("恢复上次打开的文件和文件夹", "Restore previous session"),
            ),
            (
                "打开 Markdown 工作区",
                l.t("打开 Markdown 工作区", "Open Markdown workspace"),
            ),
        ],
        s.prefs.startup,
        |s, idx| {
            s.prefs.startup = idx;
            s.persist();
        },
    );
    let language = segmented_preference(
        p,
        l.t("语言", "Language"),
        Some(l.t(
            "应用于菜单和整个界面。",
            "Applies to menus and the entire interface.",
        )),
        &[
            ("跟随系统", l.t("跟随系统", "System")),
            ("简体中文", "简体中文"),
            ("English", "English"),
        ],
        s.prefs.language,
        |s, idx| {
            s.prefs.language = idx;
            s.persist();
        },
    );
    let opening = col()
        .child(preference_row(
            s,
            p,
            "single-window",
            l.t("一窗一文件", "One file per window"),
            Some(l.t(
                "当前窗口已有文档时，其他文件会在新窗口中打开。",
                "Open additional files in a new window when one is already open.",
            )),
            s.prefs.single_window,
            |s, _| {
                s.prefs.single_window = !s.prefs.single_window;
                s.persist();
            },
        ))
        .child(preference_row(
            s,
            p,
            "cursor-end",
            l.t("打开文件时将光标移到文末", "Move cursor to end on open"),
            None,
            s.prefs.cursor_to_end,
            |s, _| {
                s.prefs.cursor_to_end = !s.prefs.cursor_to_end;
                s.persist();
            },
        ));
    let saving = col()
        .child(preference_row(
            s,
            p,
            "autosave",
            l.t("自动保存", "Auto-save"),
            Some(l.t(
                "停止输入或切换窗口后自动保存文件。",
                "Automatically save after typing pauses or window switches.",
            )),
            s.prefs.autosave,
            |s, _| {
                s.prefs.autosave = !s.prefs.autosave;
                s.persist();
            },
        ))
        .child(preference_row(
            s,
            p,
            "save-on-switch",
            l.t("切换标签页时保存", "Save on tab switch"),
            Some(l.t(
                "切换到其他文档时直接保存，不再询问。",
                "Save changes automatically when switching to another tab.",
            )),
            s.prefs.save_on_switch,
            |s, _| {
                s.prefs.save_on_switch = !s.prefs.save_on_switch;
                s.persist();
            },
        ))
        .child(preference_row(
            s,
            p,
            "restore-drafts",
            l.t("恢复未保存的草稿", "Restore unsaved drafts"),
            Some(l.t(
                "为未保存的更改保留草稿，意外退出后自动恢复。",
                "Keep recovery drafts for unsaved changes after unexpected exits.",
            )),
            s.prefs.restore_drafts,
            |s, _| {
                s.prefs.restore_drafts = !s.prefs.restore_drafts;
                s.persist();
            },
        ));
    col()
        .w_full()
        .gap(24.)
        .child(preference_group(
            p,
            l.t("启动", "Startup"),
            col().child(startup).child(language),
        ))
        .child(preference_group(
            p,
            l.t("打开文件", "Opening Files"),
            opening,
        ))
        .child(preference_group(p, l.t("保存", "Saving"), saving))
}

#[allow(
    clippy::too_many_lines,
    reason = "Keep the declarative editor preference controls together."
)]
fn editor_preferences(s: &State, p: Paint) -> El {
    let l = p.lang;
    let family = segmented_preference(
        p,
        l.t("字体", "Font Family"),
        Some(l.t(
            "应用于正文阅读、编辑区与 HTML / PDF 导出。",
            "Applies to reading, editing, and HTML / PDF export.",
        )),
        &[
            ("系统默认", l.t("系统默认", "System")),
            ("雅黑", l.t("雅黑", "Sans")),
            ("宋体", l.t("宋体", "Serif")),
            ("楷体", l.t("楷体", "Kaiti")),
            ("等宽", l.t("等宽", "Mono")),
        ],
        s.prefs.editor_font,
        |s, idx| {
            s.prefs.editor_font = idx;
            s.persist();
        },
    );
    let current_size = s.effective_font_size();
    let mut size_controls = row()
        .gap(4.)
        .center_y()
        .child(p.button("font-size-down", "−", false, |s, _| {
            s.adjust_font_size(-1);
        }))
        .child(
            p.label(format!("{current_size} px"), 14., 560.)
                .key("font-size-value")
                .px(6.),
        )
        .child(p.button("font-size-up", "＋", false, |s, _| {
            s.adjust_font_size(1);
        }));
    if s.prefs.editor_font_size.is_some() {
        size_controls = size_controls.child(p.button(
            "font-size-reset",
            l.t("恢复默认", "Reset"),
            false,
            |s, _| {
                s.prefs.editor_font_size = None;
                s.persist();
            },
        ));
    }
    let size_row = row()
        .w_full()
        .min_h(58.)
        .px(20.)
        .py(10.)
        .center_y()
        .gap(16.)
        .child(
            col()
                .grow(1.)
                .shrink()
                .min_w(0.)
                .gap(2.)
                .child(p.label(l.t("字号大小", "Font Size"), 14., 500.))
                .child(
                    p.label(
                        l.t(
                            "支持 12 px – 32 px，也可在编辑区底栏快速增减。",
                            "Supports 12 px – 32 px. You can also adjust quickly in the editor footer.",
                        ),
                        12.,
                        430.,
                    )
                    .color(p.muted)
                    .wrap()
                    .max_lines(2),
                ),
        )
        .child(size_controls);
    let preview_family = p.editor_family();
    let preview = col()
        .w_full()
        .padding(20.)
        .gap(8.)
        .fill(p.page)
        .child(
            rune::text(l.t("排版预览 · Easy MD", "Typography Preview · Easy MD"))
                .font(TextStyle::new(p.size * 1.35, 700.).family(preview_family))
                .color(p.doc_heading),
        )
        .child(
            rune::text(l.t(
                "合适的字体与字号让长文阅读更轻松。你可以在这里实时预览效果，或在编辑区底栏随时微调大小。",
                "A comfortable font and size make long-form reading effortless. Preview changes live here or fine-tune them anytime in the editor footer.",
            ))
            .font(
                TextStyle::new(p.size, 410.)
                    .family(preview_family)
                    .lh(p.size * p.line_height),
            )
            .color(p.body)
            .w_full()
            .wrap()
            .max_lines(4),
        );
    col()
        .w_full()
        .gap(24.)
        .child(preference_group(
            p,
            l.t("阅读与排版", "Reading & Typography"),
            col().child(family).child(size_row),
        ))
        .child(preference_group(p, l.t("效果预览", "Preview"), preview))
}

fn preferences_page(s: &State, p: Paint, section: u8, h: f32, width: f32) -> El {
    let l = p.lang;
    let sections = [
        ("☷", l.t("通用", "General")),
        ("◌", l.t("外观", "Appearance")),
        ("✎", l.t("编辑器", "Editor")),
    ];
    let active_section = if usize::from(section) < sections.len() {
        section
    } else {
        0
    };
    let mut navigation = col()
        .w(210.)
        .h_full()
        .padding(16.)
        .gap(3.)
        .fill(p.back.alpha(0.38));
    navigation = navigation.child(
        p.label(l.t("偏好设置", "Preferences"), 20., 680.)
            .px(12.)
            .pb(16.),
    );
    for (idx, (glyph, label)) in (0_u8..).zip(sections) {
        let selected = idx == active_section;
        navigation = navigation.child(
            row()
                .key(format!("preference-section-{idx}"))
                .role("button")
                .label(label)
                .focusable(true)
                .w_full()
                .h(40.)
                .px(12.)
                .gap(11.)
                .center_y()
                .radius(10.)
                .fill(if selected {
                    p.accent.alpha(0.14)
                } else {
                    p.ink.alpha(0.)
                })
                .hover(p.hover)
                .child(
                    col().w(22.).h(22.).center().shrink().child(
                        p.label(glyph, 17., 520.)
                            .color(if selected { p.accent } else { p.muted }),
                    ),
                )
                .child(
                    p.label(label, 14., if selected { 600. } else { 470. })
                        .color(if selected { p.accent } else { p.ink }),
                )
                .on_press(move |s: &mut State| s.dialog = Some(Dialog::Preferences(idx))),
        );
    }
    let navigation = navigation.child(spacer()).child(
        p.label(
            l.t("设置会自动保存", "Settings are saved automatically"),
            12.,
            430.,
        )
        .color(p.muted)
        .px(10.)
        .pb(4.),
    );

    let title = sections
        .get(active_section as usize)
        .map_or(l.t("通用", "General"), |(_, title)| *title);
    let body = match active_section {
        1 => appearance_preferences(s, p, col().w_full().gap(0.)),
        2 => editor_preferences(s, p),
        _ => general_preferences(s, p),
    };
    let mut main = col()
        .w((width - 210.).max(0.))
        .h_full()
        .min_w(0.)
        .padding(28.)
        .gap(18.);
    main = main.child(
        row()
            .w_full()
            .center_y()
            .child(p.label(title, 26., 700.))
            .child(spacer())
            .child(p.button("sheet-close", l.t("完成", "Done"), false, |s, _| {
                s.dialog = None;
            })),
    );
    row()
        .w_full()
        .h_full()
        .child(navigation)
        .child(main.child(body.h((h - 100.).max(260.)).scroll(SCROLL)))
}
#[allow(
    clippy::too_many_lines,
    clippy::many_single_char_names,
    reason = "Keep the declarative component tree in layout order."
)]
fn content(s: &State, d: &Dialog, p: Paint, h: f32) -> (&'static str, El) {
    let l = p.lang;
    let mut body = col().w_full().gap(3.);
    match d {
        Dialog::Preferences(_) => unreachable!("preferences dialogs use the full-window layout"),
        Dialog::Welcome => {
            let welcome = col()
                .w_full()
                .pt(8.)
                .pb(4.)
                .gap(14.)
                .center()
                .child(icon(&OPEN_FOLDER, 44.).color(p.accent))
                .child(
                    p.label(
                        l.t(
                            "选择一个本地文件夹作为工作区，直接管理与编辑本地 Markdown 文档。",
                            "Choose a local folder as your workspace to manage and edit Markdown documents directly.",
                        ),
                        13.5,
                        450.,
                    )
                    .color(p.muted)
                    .w_full()
                    .wrap()
                    .max_lines(3),
                )
                .child(
                    row()
                        .w_full()
                        .pt(6.)
                        .gap(8.)
                        .child(spacer())
                        .child(p.button("welcome-later", l.t("稍后", "Later"), false, |s, _| {
                            s.dialog = None;
                        }))
                        .child(
                            p.button(
                                "welcome-open-folder",
                                l.t("打开文件夹", "Open Folder"),
                                true,
                                |s, _| {
                                    crate::pick(s, true);
                                },
                            )
                            .px(16.)
                            .h(34.),
                        ),
                );
            (l.t("欢迎使用 Easy MD", "Welcome to Easy MD"), welcome)
        }
        Dialog::New(_) | Dialog::Rename(_) | Dialog::Cell(..) => {
            let title = match d {
                Dialog::Cell(..) => l.t("编辑单元格", "Edit Cell"),
                Dialog::Rename(_) => l.t("重命名", "Rename"),
                Dialog::New(true) => l.t("新建文件夹", "New Folder"),
                _ => l.t("新建 Markdown 文件", "New Markdown File"),
            };
            body = body
                .child(
                    field(&s.name, p, "name", l.t("输入名称", "Enter name"))
                        .w_full()
                        .on_edit(|s: &mut State| &mut s.name)
                        .on_submit(State::submit),
                )
                .child(
                    row()
                        .w_full()
                        .pt(12.)
                        .child(spacer())
                        .child(p.button("cancel", l.t("取消", "Cancel"), false, |s, _| {
                            s.dialog = None;
                        }))
                        .child(p.button("confirm", l.t("确定", "OK"), true, State::submit)),
                );
            (title, body)
        }
        Dialog::Add => (
            l.t("文件", "File"),
            body.child(option(
                p,
                "new-note",
                l.t(
                    "新建 Markdown 文件    Ctrl+N",
                    "New Markdown File    Ctrl+N",
                ),
                |s, tx| {
                    s.prompt(Dialog::New(false), tx);
                },
            ))
            .child(option(
                p,
                "new-folder",
                l.t("新建文件夹    Ctrl+Shift+N", "New Folder    Ctrl+Shift+N"),
                |s, tx| s.prompt(Dialog::New(true), tx),
            ))
            .child(option(
                p,
                "open-note",
                l.t("打开文件…", "Open File…"),
                |s, _| {
                    crate::pick(s, false);
                },
            ))
            .child(option(
                p,
                "open-folder",
                l.t("打开文件夹…", "Open Folder…"),
                |s, _| {
                    crate::pick(s, true);
                },
            )),
        ),
        Dialog::DocTheme => {
            let mut list = col().w_full().gap(4.);
            let follow_active = s.prefs.paper == 0;
            list = list.child(
                row()
                    .key("doc-theme-0")
                    .role("button")
                    .label(l.t("随界面", "Follow UI"))
                    .focusable(true)
                    .w_full()
                    .h(38.)
                    .px(10.)
                    .gap(10.)
                    .center_y()
                    .radius(9.)
                    .fill(if follow_active {
                        p.accent.alpha(0.14)
                    } else {
                        p.ink.alpha(0.)
                    })
                    .hover(p.hover)
                    .child(el().size(18., 18.).radius(9.).fill(p.bg).border(1., p.line))
                    .child(
                        p.label(
                            l.t(
                                "随界面（自动切换白纸 / 夜读）",
                                "Follow UI (auto Paper / Night)",
                            ),
                            13.5,
                            500.,
                        )
                        .grow(1.)
                        .shrink()
                        .min_w(0.),
                    )
                    .child(
                        p.label(if follow_active { "✓" } else { "" }, 13., 600.)
                            .color(p.accent),
                    )
                    .on_press(|s: &mut State| {
                        s.prefs.paper = 0;
                        s.dialog = None;
                        s.persist();
                    }),
            );
            for theme in easy_md_theme::DOC_THEMES {
                let id = theme.id;
                let active = s.prefs.paper == id;
                let theme_name = if l.is_en() { theme.name_en } else { theme.name };
                list = list.child(
                    row()
                        .key(format!("doc-theme-{id}"))
                        .role("button")
                        .label(theme_name)
                        .focusable(true)
                        .w_full()
                        .h(38.)
                        .px(10.)
                        .gap(10.)
                        .center_y()
                        .radius(9.)
                        .fill(if active {
                            p.accent.alpha(0.14)
                        } else {
                            p.ink.alpha(0.)
                        })
                        .hover(p.hover)
                        .child(
                            row()
                                .size(18., 18.)
                                .radius(9.)
                                .center()
                                .fill(color(theme.page))
                                .border(1., color(theme.border))
                                .child(el().size(7., 7.).radius(3.5).fill(color(theme.accent))),
                        )
                        .child(
                            p.label(theme_name, 13.5, if active { 600. } else { 490. })
                                .grow(1.)
                                .shrink()
                                .min_w(0.),
                        )
                        .child(
                            p.label(if active { "✓" } else { "" }, 13., 600.)
                                .color(p.accent),
                        )
                        .on_press(move |s: &mut State| {
                            s.prefs.paper = id;
                            s.dialog = None;
                            s.persist();
                        }),
                );
            }
            (l.t("Markdown 文档主题", "Markdown Theme"), list)
        }
        Dialog::Sort(local) => {
            let folder = s.current().map(|entry| entry.path.clone());
            let active = if *local {
                folder.as_ref().and_then(|folder| {
                    s.prefs
                        .folder_sorts
                        .iter()
                        .find(|(path, _)| path == folder)
                        .map(|(_, n)| *n)
                })
            } else {
                Some(s.prefs.sort)
            };
            for (idx, key, title) in [
                (
                    None,
                    "跟随默认排序",
                    l.t("跟随默认排序", "Follow default sort"),
                ),
                (
                    Some(0),
                    "类型（文件夹优先）",
                    l.t("类型（文件夹优先）", "Kind (folders first)"),
                ),
                (Some(4), "名称", l.t("名称", "Name")),
                (Some(1), "最近修改", l.t("最近修改", "Date modified")),
                (Some(3), "最近创建", l.t("最近创建", "Date created")),
                (Some(2), "最近访问", l.t("最近访问", "Date opened")),
            ] {
                if idx.is_none() && !local {
                    continue;
                }
                let label = if active == idx {
                    format!("✓  {title}")
                } else {
                    title.into()
                };
                let current = if *local { folder.clone() } else { None };
                body = body.child(option(p, key, &label, move |s, _| {
                    if let Some(path) = &current {
                        s.prefs.folder_sorts.retain(|(p, _)| p != path);
                        if let Some(n) = idx {
                            s.prefs.folder_sorts.push((path.clone(), n));
                        }
                    } else if let Some(n) = idx {
                        s.prefs.sort = n;
                    }
                    s.dialog = None;
                    s.persist();
                }));
            }
            (
                if *local {
                    l.t("当前文件夹排序", "Sort This Folder")
                } else {
                    l.t("默认排序", "Default Sort")
                },
                body,
            )
        }
        Dialog::Options => {
            body = body
                .child(option(
                    p,
                    "new",
                    l.t("新建或打开…", "New or Open…"),
                    |s, tx| {
                        s.prompt(Dialog::Add, tx);
                    },
                ))
                .child(option(
                    p,
                    "recent",
                    l.t("最近打开的文件", "Recent Files"),
                    |s, tx| {
                        s.prompt(Dialog::Recent, tx);
                    },
                ))
                .child(option(p, "trash", l.t("回收站", "Trash"), |s, tx| {
                    s.prompt(Dialog::Trash, tx);
                }));
            if !s.moves.is_empty() {
                body = body.child(option(
                    p,
                    "undo-move",
                    l.t("撤销上次移动或重命名", "Undo last move or rename"),
                    |s, _| s.undo_move(),
                ));
            }
            if s.active_pdf().is_some() {
                body = body.child(option(
                    p,
                    "reload-pdf",
                    l.t("重新加载 PDF", "Reload PDF"),
                    |s, _| {
                        s.dialog = None;
                        s.reload_pdf();
                    },
                ));
            } else if let Some(i) = s.active {
                let path = s.tabs[i].path.clone();
                let history_path = path.clone();
                let resources_path = path.clone();
                body = body
                    .child(option(
                        p,
                        "save-as",
                        l.t("另存为…    Ctrl+Shift+S", "Save As…    Ctrl+Shift+S"),
                        move |s, _| {
                            s.dialog = None;
                            s.save(i, true);
                        },
                    ))
                    .child(option(
                        p,
                        "history",
                        l.t("版本历史", "Version History"),
                        move |s, tx| {
                            s.prompt(Dialog::History(history_path.clone()), tx);
                        },
                    ))
                    .child(option(
                        p,
                        "resources",
                        l.t("资源管理", "Manage Assets"),
                        move |s, tx| {
                            s.prompt(Dialog::Resources(resources_path.clone()), tx);
                        },
                    ))
                    .child(option(
                        p,
                        "export-html",
                        l.t("导出 HTML…", "Export HTML…"),
                        |s, _| {
                            s.export_current(false);
                        },
                    ))
                    .child(option(
                        p,
                        "export-print",
                        l.t("导出打印版…", "Export Print HTML…"),
                        |s, _| {
                            s.export_current(true);
                        },
                    ))
                    .child(option(
                        p,
                        "export-pdf",
                        l.t("导出 PDF…", "Export PDF…"),
                        |s, _| {
                            s.export_pdf_current();
                        },
                    ));
            } else {
                body = body
                    .child(option(
                        p,
                        "folder-sort",
                        l.t("当前文件夹排序…", "Sort This Folder…"),
                        |s, tx| s.prompt(Dialog::Sort(true), tx),
                    ))
                    .child(option(
                        p,
                        "default-sort",
                        l.t("默认排序…", "Default Sort…"),
                        |s, tx| {
                            s.prompt(Dialog::Sort(false), tx);
                        },
                    ));
                body = body.child(option(
                    p,
                    "refresh",
                    l.t("重新扫描", "Rescan"),
                    |s, _| {
                        s.refresh();
                        s.dialog = None;
                    },
                ));
            }
            (
                l.t("更多", "More"),
                body.child(option(
                    p,
                    "preferences",
                    l.t("偏好设置", "Preferences"),
                    |s, tx| {
                        s.prompt(Dialog::Preferences(0), tx);
                    },
                )),
            )
        }
        Dialog::Cover(path) => {
            let reset = path.clone();
            body = body.child(option(
                p,
                "auto-cover",
                l.t("自动预览文件", "Auto preview"),
                move |s, _| s.set_cover(&reset, None),
            ));
            for (n, (key, label)) in (0u8..).zip([
                ("雾蓝", l.t("雾蓝", "Mist Blue")),
                ("薄荷", l.t("薄荷", "Mint")),
                ("杏仁", l.t("杏仁", "Almond")),
                ("丁香", l.t("丁香", "Lilac")),
                ("珊瑚", l.t("珊瑚", "Coral")),
            ]) {
                let folder = path.clone();
                let on = s.prefs.folder_covers.get(path) == Some(&FolderCover::Tint(n));
                let title = if on {
                    format!("✓  {label}")
                } else {
                    label.to_owned()
                };
                body = body.child(option(p, key, &title, move |s, _| {
                    s.set_cover(&folder, Some(FolderCover::Tint(n)));
                }));
            }
            let dest = path.clone();
            body = body.child(option(
                p,
                "choose-picture",
                l.t("选择本地图片…", "Choose Local Image…"),
                move |s, _| {
                    let filter_name = s.lang().t("图片", "Images");
                    if let Some(file) = rfd::FileDialog::new()
                        .add_filter(filter_name, &["jpg", "jpeg", "png", "webp"])
                        .pick_file()
                    {
                        s.set_cover(&dest, Some(FolderCover::Picture(file)));
                    }
                },
            ));
            (l.t("文件夹封面", "Folder Cover"), body)
        }
        Dialog::History(path) => {
            if s.dialog_history.is_empty() {
                body = body.child(
                    p.label(l.t("暂无版本历史", "No version history yet"), 14., 450.)
                        .color(p.muted),
                );
            } else if s.dialog_history.len() > 6 {
                body = body.h((h * 0.6).min(360.)).scroll(SCROLL);
            }
            for (index, (snapshot, size)) in s.dialog_history.iter().enumerate() {
                let title = if l.is_en() {
                    format!("Revision {} · {} bytes", index + 1, size)
                } else {
                    format!("版本 {} · {} 字节", index + 1, size)
                };
                let target = path.clone();
                let restore_snapshot = snapshot.clone();
                let preview_target = path.clone();
                let preview_snapshot = snapshot.clone();
                body = body.child(
                    row()
                        .w_full()
                        .gap(6.)
                        .center_y()
                        .child(
                            option(p, &format!("history-{index}"), &title, move |s, _| {
                                s.restore_history(&target, &restore_snapshot);
                            })
                            .grow(1.)
                            .shrink()
                            .min_w(0.),
                        )
                        .child(
                            p.button(
                                &format!("preview-{index}"),
                                l.t("预览", "Preview"),
                                false,
                                move |s, _| {
                                    s.open_history_preview(
                                        preview_target.clone(),
                                        preview_snapshot.clone(),
                                    );
                                },
                            )
                            .h(28.),
                        ),
                );
            }
            (l.t("版本历史", "Version History"), body)
        }
        Dialog::HistoryPreview(path, snapshot) => {
            let history_path = path.clone();
            let current = s
                .tabs
                .iter()
                .find(|tab| tab.path == *path)
                .map_or_else(String::new, |tab| tab.source().to_owned());
            let mut preview = String::new();
            for line in s.dialog_history_preview.lines().take(18) {
                preview.push_str("− ");
                preview.push_str(line);
                preview.push('\n');
            }
            for line in current.lines().take(18) {
                preview.push_str("＋ ");
                preview.push_str(line);
                preview.push('\n');
            }
            body = body
                .child(
                    p.label(
                        l.t("− 历史版本    ＋ 当前草稿", "− Revision    + Current Draft"),
                        13.,
                        560.,
                    )
                    .color(p.muted),
                )
                .child(p.label(preview, 12., 450.).w_full().wrap().max_lines(38))
                .child(
                    row()
                        .w_full()
                        .pt(10.)
                        .child(spacer())
                        .child(p.button(
                            "preview-back",
                            l.t("返回", "Back"),
                            false,
                            move |s, _| {
                                s.open_history_dialog(history_path.clone());
                            },
                        ))
                        .child(p.button(
                            "preview-restore",
                            l.t("恢复此版本", "Restore Revision"),
                            true,
                            {
                                let path = path.clone();
                                let snapshot = snapshot.clone();
                                move |s, _| s.restore_history(&path, &snapshot)
                            },
                        )),
                );
            (l.t("历史版本预览", "Revision Preview"), body)
        }
        Dialog::Resources(path) => {
            body = body.child(
                p.label(
                    l.t(
                        "图片和附件位于 Markdown 文件旁的 media.assets 目录。清理操作只删除当前文档未引用的图片。",
                        "Images and attachments are stored in the media.assets folder next to your Markdown file. Cleanup removes only images unreferenced by this document.",
                    ),
                    13.,
                    450.,
                )
                .wrap()
                .w_full(),
            );
            if s.dialog_assets.is_empty() {
                body = body.child(p.label(
                    l.t("暂无本地图片资源", "No local image assets"),
                    14.,
                    450.,
                ));
            } else {
                for (index, asset) in s.dialog_assets.iter().enumerate() {
                    let name = asset.path.file_name().unwrap_or_default().to_string_lossy();
                    let label = if l.is_en() {
                        format!("{name} · {} bytes", asset.size)
                    } else {
                        format!("{name} · {} 字节", asset.size)
                    };
                    body = body.child(
                        option(p, &format!("asset-{index}"), &label, |_, _| {})
                            .help(asset.path.display().to_string()),
                    );
                }
            }
            let target = path.clone();
            body = body.child(option(
                p,
                "cleanup-assets",
                l.t("清理未使用资源", "Clean Up Unused Assets"),
                move |s, _| {
                    s.cleanup_unused_assets(&target);
                },
            ));
            (l.t("资源管理", "Manage Assets"), body)
        }
        Dialog::Tab(path) => {
            let index = s.tabs.iter().position(|t| t.path == *path);
            let has_right = index.is_some_and(|i| i + 1 < s.tabs.len());
            let has_others = s.tabs.len() > 1 && index.is_some();
            let reveal_path = path.clone();
            let copy_path = path.clone();
            let window_path = path.clone();
            if let Some(i) = index {
                body = body.child(option(
                    p,
                    "tab-close",
                    l.t("关闭标签页", "Close Tab"),
                    move |s, _| {
                        s.dialog = None;
                        s.close(i);
                    },
                ));
                if has_right {
                    body = body.child(option(
                        p,
                        "tab-close-right",
                        l.t("关闭右侧标签页", "Close Tabs to the Right"),
                        move |s, _| s.close_tabs_to_right(i),
                    ));
                }
                if has_others {
                    body = body.child(option(
                        p,
                        "tab-close-others",
                        l.t("关闭其他标签页", "Close Other Tabs"),
                        move |s, _| s.close_other_tabs(i),
                    ));
                }
                body = body.child(el().w_full().h(1.).my(4.).fill(p.line));
            }
            body = body
                .child(option(
                    p,
                    "tab-reveal",
                    l.t("在资源管理器显示", "Reveal in File Explorer"),
                    move |s, tx| {
                        s.dialog = None;
                        if let Err(e) = tx.reveal_path(&reveal_path) {
                            let prefix = s
                                .lang()
                                .t("无法在资源管理器显示", "Unable to reveal in explorer");
                            s.message = format!("{prefix} · {e}");
                        }
                    },
                ))
                .child(option(
                    p,
                    "tab-copy-path",
                    l.t("复制路径", "Copy Path"),
                    move |s, tx| {
                        tx.copy(copy_path.display().to_string());
                        s.dialog = None;
                        s.message = s.lang().t("已复制文件路径", "File path copied").into();
                    },
                ))
                .child(option(
                    p,
                    "tab-open-new-window",
                    l.t("在新窗口打开", "Open in New Window"),
                    move |s, _| s.open_in_new_window(&window_path),
                ));
            (l.t("标签页操作", "Tab Actions"), body)
        }
        Dialog::Item(path) => {
            if s.entry(path).is_some_and(|e| e.folder) {
                let folder = path.clone();
                body = body.child(option(
                    p,
                    "cover",
                    l.t("文件夹封面…", "Folder Cover…"),
                    move |s, tx| {
                        s.prompt(Dialog::Cover(folder.clone()), tx);
                    },
                ));
            }
            let pinned = s.prefs.pins.contains(path);
            let pin = path.clone();
            let rename = path.clone();
            let mv = path.clone();
            let go = path.clone();
            let remove = path.clone();
            (
                l.t("项目操作", "Item Actions"),
                body.child(option(p, "open", l.t("打开", "Open"), move |s, _| {
                    s.go(&go);
                }))
                .child(option(
                    p,
                    "pin",
                    if pinned {
                        l.t("取消置顶", "Unpin")
                    } else {
                        l.t("置顶到侧栏", "Pin to Sidebar")
                    },
                    move |s, _| {
                        if pinned {
                            s.prefs.pins.retain(|p| p != &pin);
                        } else {
                            s.prefs.pins.insert(0, pin.clone());
                        }
                        s.persist();
                        s.dialog = None;
                    },
                ))
                .child(option(
                    p,
                    "rename",
                    l.t("重命名", "Rename"),
                    move |s, tx| {
                        s.prompt(Dialog::Rename(rename.clone()), tx);
                    },
                ))
                .child(option(
                    p,
                    "move",
                    l.t("移动到…", "Move to…"),
                    move |s, tx| {
                        s.prompt(Dialog::Move(mv.clone()), tx);
                    },
                ))
                .child(option(
                    p,
                    "remove",
                    l.t("移入回收站…", "Move to Trash…"),
                    move |s, tx| {
                        s.prompt(Dialog::Remove(remove.clone()), tx);
                    },
                )),
            )
        }
        Dialog::Root(path) => {
            let root = path.clone();
            body = body.child(
                p.label(root.display().to_string(), 13., 480.)
                    .wrap()
                    .max_lines(3),
            );
            if s.libraries.len() > 1 {
                body = body.child(option(
                    p,
                    "forget",
                    l.t(
                        "从侧栏移除，保留本地文件",
                        "Remove from sidebar (keep local files)",
                    ),
                    move |s, _| s.forget(&root),
                ));
            } else {
                body = body.child(
                    p.label(
                        l.t(
                            "添加其他 Markdown 工作区后即可移除此项",
                            "Add another workspace before removing this one",
                        ),
                        13.,
                        450.,
                    )
                    .color(p.muted),
                );
            }
            (l.t("Markdown 工作区", "Markdown Workspace"), body)
        }
        Dialog::Remove(path) => {
            let file = path.clone();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            (
                l.t("移入回收站？", "Move to Trash?"),
                body.child(
                    p.label(
                        if l.is_en() {
                            format!("“{name}” and its contents will be moved to the workspace trash and can be restored from the More menu.")
                        } else {
                            format!("「{name}」及其全部内容将移到库内回收站，可在更多菜单中恢复。")
                        },
                        14.,
                        450.,
                    )
                    .wrap()
                    .max_lines(5)
                    .w_full(),
                )
                .child(
                    row()
                        .w_full()
                        .pt(12.)
                        .child(spacer())
                        .child(p.button("cancel", l.t("取消", "Cancel"), false, |s, _| {
                            s.dialog = None;
                        }))
                        .child(p.button(
                            "confirm-remove",
                            l.t("移入回收站", "Move to Trash"),
                            true,
                            move |s, _| {
                                s.trash(&file);
                            },
                        )),
                ),
            )
        }
        Dialog::Trash => {
            if s.prefs.trash.is_empty() {
                body = body.child(p.label(l.t("回收站为空", "Trash is empty"), 14., 450.));
            } else if s.prefs.trash.len() > 7 {
                body = body.h((h * 0.6).min(380.)).scroll(SCROLL);
            }
            for (i, (path, _)) in s.prefs.trash.iter().enumerate() {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let label = if l.is_en() {
                    format!("Restore    {name}")
                } else {
                    format!("恢复    {name}")
                };
                body = body.child(
                    option(p, &format!("restore-{i}"), &label, move |s, _| {
                        s.restore(i);
                    })
                    .help(path.display().to_string()),
                );
            }
            (l.t("回收站", "Trash"), body)
        }
        Dialog::Recent | Dialog::Move(_) => {
            let mut paths = vec![];
            let title = if let Dialog::Move(src) = d {
                for l in &s.libraries {
                    let mut nodes = vec![&l.root];
                    l.root.collect(&mut nodes);
                    for e in nodes {
                        if e.folder && !e.path.starts_with(src) && src.parent() != Some(&e.path) {
                            paths.push(e.path.clone());
                        }
                    }
                }
                l.t("移动到", "Move to")
            } else {
                paths.clone_from(&s.prefs.recent);
                l.t("最近打开的文件", "Recent Files")
            };
            if paths.is_empty() {
                body = body.child(p.label(l.t("暂无文件", "No files"), 14., 450.));
            }
            if paths.len() > 7 {
                body = body.h((h * 0.6).min(380.)).scroll(SCROLL);
            }
            for (i, path) in paths.into_iter().enumerate() {
                let dlg = d.clone();
                let name = path.display().to_string();
                body = body.child(option(p, &format!("dest-{i}"), &name, move |s, _| {
                    if let Dialog::Move(src) = &dlg {
                        s.move_to(
                            src,
                            &path,
                            &src.file_name().unwrap_or_default().to_string_lossy(),
                        );
                    } else {
                        s.go(&path);
                    }
                }));
            }
            (title, body)
        }
    }
}
fn preferences_dialog(s: &State, p: Paint, section: u8, width: f32, h: f32) -> El {
    let panel_w = (width - 24.).clamp(620., 1040.);
    let panel_h = (h - 18.).clamp(460., 860.);
    let panel = row()
        .key("preferences-sheet")
        .role("dialog")
        .label(p.lang.t("偏好设置", "Preferences"))
        .size(panel_w, panel_h)
        .radius(18.)
        .border(1., p.line)
        .shadow(9., 36., Color::BLACK.alpha(0.2))
        .clip_rounded(18.)
        .hit()
        .on_press(|_: &mut State| {})
        .fill(p.paper.alpha(if s.prefs.solid { 1. } else { 0.96 }))
        .child(preferences_page(s, p, section, panel_h, panel_w));
    col()
        .key("preferences-overlay")
        .absolute(0., 0.)
        .size(width, h)
        .center()
        .child(
            el().key("preferences-backdrop")
                .absolute(0., 0.)
                .size(width, h)
                .fill(Color::BLACK.alpha(0.22))
                .on_background_press(|s: &mut State| {
                    s.dialog = None;
                    s.message.clear();
                }),
        )
        .child(panel)
}

fn context_menu_popup(
    s: &State,
    d: &Dialog,
    p: Paint,
    anchor: (f32, f32),
    width: f32,
    h: f32,
) -> El {
    let (title, body) = content(s, d, p, h);
    let menu_w = if matches!(d, Dialog::Root(_)) {
        268_f32
    } else {
        212_f32
    }
    .min(width - 20.);
    let est_h = match d {
        Dialog::Tab(_) => 236.,
        Dialog::Item(_) => 240.,
        _ => 140.,
    };
    let left = anchor.0.min((width - menu_w - 10.).max(10.)).max(10.);
    let top = anchor.1.min((h - est_h - 10.).max(10.)).max(10.);
    let mut panel = col()
        .key("context-menu")
        .role("menu")
        .label(title)
        .absolute(left, top)
        .w(menu_w)
        .padding(6.)
        .radius(12.)
        .border(1., p.line)
        .shadow(6., 22., Color::BLACK.alpha(0.18))
        .clip_rounded(12.)
        .fill(p.paper.alpha(if s.prefs.solid { 1. } else { 0.96 }))
        .child(body);
    if !s.prefs.solid {
        panel = panel
            .system_material(SystemMaterial::Popover)
            .backdrop_blur(p.blur);
    }
    el().key("context-menu-overlay")
        .absolute(0., 0.)
        .size(width, h)
        .child(
            el().key("context-menu-backdrop")
                .absolute(0., 0.)
                .size(width, h)
                .fill(Color::BLACK.alpha(0.))
                .on_background_press(|s: &mut State| {
                    s.dialog = None;
                    s.menu_anchor = None;
                    s.message.clear();
                }),
        )
        .child(panel)
}

pub(super) fn dialog(s: &State, d: &Dialog, p: Paint, width: f32, h: f32) -> El {
    if let Dialog::Preferences(section) = d {
        return preferences_dialog(s, p, *section, width, h);
    }
    if matches!(d, Dialog::Tab(_) | Dialog::Item(_) | Dialog::Root(_))
        && let Some(anchor) = s.menu_anchor
    {
        return context_menu_popup(s, d, p, anchor, width, h);
    }
    let (title, body) = content(s, d, p, h);
    let mut panel = col()
        .key("sheet")
        .role("dialog")
        .label(title)
        .w(390_f32.min(width - 24.))
        .padding(17.)
        .radius(18.)
        .border(1., p.line)
        .shadow(9., 36., Color::BLACK.alpha(0.16))
        .clip_rounded(18.)
        .fill(p.paper.alpha(if s.prefs.solid { 1. } else { 0.93 }));
    if !s.prefs.solid {
        panel = panel
            .system_material(SystemMaterial::Popover)
            .backdrop_blur(p.blur);
    }
    panel = panel
        .child(
            row()
                .w_full()
                .center_y()
                .pb(11.)
                .pl(7.)
                .child(p.label(title, 17., 670.))
                .child(spacer())
                .child(p.tool(
                    "sheet-close",
                    p.lang.t("关闭", "Close"),
                    &CLOSE,
                    |s, _| s.dialog = None,
                )),
        )
        .child(body);
    col()
        .key("dialog-overlay")
        .absolute(0., 0.)
        .size(width, h)
        .center()
        .child(
            el().key("dialog-backdrop")
                .absolute(0., 0.)
                .size(width, h)
                .fill(Color::BLACK.alpha(0.17))
                .on_background_press(|s: &mut State| {
                    s.dialog = None;
                    s.message.clear();
                }),
        )
        .child(panel)
}
