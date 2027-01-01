use super::*;
use rune::{Env, Key, KeyEvent, Runtime};
use std::{
    fmt::Write as _,
    fs,
    path::Path,
    time::{Duration, Instant},
};

fn launch_empty(home: &Path) -> Runtime<State> {
    let state = State::load(home.to_owned(), None).unwrap();
    let mut rt = App::new(spec())
        .init(move || state)
        .titlebar(view::TITLEBAR)
        .on_key_capture(keys)
        .headless_runtime((1320., 840.), Env::new(false, 1.));
    rt.frame(0.);
    rt
}

fn launch(home: &Path) -> Runtime<State> {
    let notes = home.join("Markdown");
    let initial = if home.join("settings.json").exists() {
        None
    } else {
        if !notes.exists() {
            starter::seed(&notes).unwrap();
        }
        Some(notes)
    };
    let state = State::load(home.to_owned(), initial).unwrap();
    let mut rt = App::new(spec())
        .init(move || state)
        .titlebar(view::TITLEBAR)
        .on_key_capture(keys)
        .headless_runtime((1320., 840.), Env::new(false, 1.));
    rt.frame(0.);
    rt
}

#[test]
fn first_launch_prompts_to_open_folder_without_seeding_samples() {
    let dir = tempfile::tempdir().unwrap();
    let rt = launch_empty(dir.path());
    assert!(!dir.path().join("Markdown").exists());
    assert!(rt.state.libraries.is_empty());
    assert!(rt.state.current().is_none());
    assert_eq!(rt.state.dialog, Some(Dialog::Welcome));
    assert!(rt.find("welcome-open-folder").is_some());
    assert!(rt.find("open-workspace").is_some());
    assert!(rt.find("sidebar-open-folder").is_some());
}

#[test]
fn app_icon_asset_is_a_valid_png_signature() {
    let bytes = include_bytes!("../assets/app-icon.png");
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
}

fn click(rt: &mut Runtime<State>, key: &str) {
    assert!(rt.find(key).is_some(), "missing {key}");
    rt.click(key);
    rt.frame(0.05);
}

#[test]
fn pdf_tree_opens_read_only_and_never_writes_as_markdown() {
    let home = tempfile::tempdir().unwrap();
    let notes = home.path().join("Markdown");
    fs::create_dir(&notes).unwrap();
    let path = notes.join("附件.PDF");
    let bytes = b"%PDF-\xff\xfe";
    fs::write(&path, bytes).unwrap();
    let mut rt = launch(home.path());
    click(&mut rt, "branch-0");
    assert!(rt.find("pdf-preview").is_some());
    for key in ["save", "编辑", "源码", "search", "body"] {
        assert!(rt.find(key).is_none(), "{key}");
    }
    for key in ['s', 'e', 'f'] {
        rt.key(KeyEvent::from(Key::Command(key)));
        rt.frame(0.02);
    }
    assert!(!rt.state.searching);
    let deadline = Instant::now() + Duration::from_secs(10);
    while rt.find("pdf-error").is_none() {
        assert!(Instant::now() < deadline, "missing PDF error state");
        std::thread::sleep(Duration::from_millis(20));
        rt.frame(0.02);
    }
    let tab = &mut rt.state.tabs[0];
    assert!(tab.mode == Mode::Read && !tab.editing);
    assert!(tab.save(&path).is_err());
    assert!(tab.take_autosave_request(Instant::now()).is_none());
    click(&mut rt, "more");
    assert!(rt.find("reload-pdf").is_some());
    assert!(rt.find("export-pdf").is_none());
    click(&mut rt, "reload-pdf");
    assert!(rt.state.flush());
    rt.state.close(0);
    assert_eq!(rt.state.tabs.len(), 0);
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[cfg(windows)]
#[test]
fn pdf_renders_pages_and_preserves_view_across_tabs() {
    fn wait_page(rt: &mut Runtime<State>) -> [f32; 4] {
        let end = Instant::now() + Duration::from_secs(12);
        loop {
            rt.frame(0.02);
            let pdf = rt.state.active_pdf().unwrap();
            if let Some(Err(err)) = &pdf.frame {
                panic!("PDF load failed: {err}");
            }
            if rt.find("pdf-page").is_some() {
                return bounds(rt, "pdf-page");
            }
            assert!(Instant::now() < end, "PDF timeout: {:?}", pdf.frame);
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let home = tempfile::tempdir().unwrap();
    let notes = home.path().join("Markdown");
    fs::create_dir(&notes).unwrap();
    let path = notes.join("测试 1.pdf");
    let bytes = include_bytes!("../tests/fixtures/pages.pdf");
    fs::write(&path, bytes).unwrap();
    fs::write(notes.join("笔记.md"), "# 草稿").unwrap();
    let mut rt = launch(home.path());
    click(&mut rt, "card-0");
    let [x, _, w, h] = wait_page(&mut rt);
    assert!(x > 224. && h > w && h <= 754.);
    assert_eq!(rt.state.active_pdf().unwrap().count, 2);
    click(&mut rt, "pdf-plus");
    assert!(bounds(&rt, "pdf-page")[2] > w);
    click(&mut rt, "pdf-fit");
    assert!(rt.state.active_pdf().unwrap().fit_width);
    for _ in 0..30 {
        rt.frame(1. / 60.);
    }
    assert!(bounds(&rt, "pdf-page")[2] > 1000.);
    click(&mut rt, "pdf-next");
    rt.key(KeyEvent::from(Key::PageUp));
    rt.key(KeyEvent::from(Key::End));
    let [_, _, w, h] = wait_page(&mut rt);
    assert!(w > h);
    click(&mut rt, "branch-1");
    assert!(rt.find("save").is_some());
    click(&mut rt, "tab-0");
    wait_page(&mut rt);
    let pdf = rt.state.active_pdf().unwrap();
    assert!(pdf.fit_width && pdf.page == 1);
    assert!(rt.state.flush());
    assert_eq!(fs::read(path).unwrap(), bytes);
}

fn type_text(rt: &mut Runtime<State>, text: &str) {
    rt.key(KeyEvent::from(Key::Text(text.to_owned())));
    rt.frame(0.02);
}

#[test]
fn walk_cards_edit_save_and_restore() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = launch(dir.path());
    let folder = rt.state.current().unwrap().children[0].path.clone();
    click(&mut rt, "card-0");
    assert_eq!(rt.state.current().unwrap().path, folder);
    click(&mut rt, "card-0");
    assert_eq!(rt.state.active, Some(0));
    click(&mut rt, "block-0");
    type_text(&mut rt, "新标题");
    assert!(rt.state.tabs[0].dirty());
    let path = rt.state.tabs[0].path.clone();
    click(&mut rt, "save");
    assert!(fs::read_to_string(&path).unwrap().contains("新标题"));
    click(&mut rt, "预览");
    assert!(rt.state.tabs[0].mode == Mode::Read);
    click(&mut rt, "源码");
    type_text(&mut rt, "正文测试");
    assert!(rt.state.tabs[0].dirty());
    let now = Instant::now();
    rt.state.tabs[0].autosave(now).unwrap();
    rt.state.tabs[0]
        .autosave(now + Duration::from_secs(2))
        .unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("正文测试"));
    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.05);
    click(&mut rt, "view");
    assert!(rt.state.prefs.list);
    let reopened = State::load(dir.path().to_owned(), None).unwrap();
    assert_eq!(reopened.prefs.recent[0], path);
    assert!(reopened.prefs.list);
    assert_eq!(reopened.current().unwrap().path, folder);
}

#[test]
fn active_find_bar_accepts_text_after_opening() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = launch(dir.path());
    click(&mut rt, "card-0");
    click(&mut rt, "card-0");
    click(&mut rt, "search");
    assert!(rt.state.searching);
    assert!(rt.find("query").is_some());
    let opened_query = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("query"))
        .unwrap();
    assert!(
        opened_query.focused && opened_query.caret.is_some(),
        "query should auto-focus with caret on open: focused={} caret={:?}",
        opened_query.focused,
        opened_query.caret
    );
    rt.frame(1.0);
    click(&mut rt, "query");
    let query_el = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("query"))
        .unwrap();
    let caret = query_el.caret.expect("query should show caret");
    let shell = bounds(&rt, "find-input-shell");
    let caret_center = caret[1] + caret[3] * 0.5;
    let shell_center = shell[1] + shell[3] * 0.5;
    assert!(
        query_el.focused && (caret_center - shell_center).abs() <= 2.5,
        "query caret should be vertically centered: caret={caret:?} shell={shell:?}"
    );
    type_text(&mut rt, "标题");
    assert_eq!(rt.state.query.text, "标题");
    assert!(
        rt.state.file_query.text.is_empty(),
        "in-file search must not change sidebar file search"
    );
    let query_after = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("query"))
        .unwrap();
    assert!(
        query_after.caret.is_some(),
        "query should keep caret after typing: {:?}",
        query_after.caret
    );
    click(&mut rt, "find-replace-toggle");
    assert!(rt.state.find_replace_open);
    let bar = bounds(&rt, "find-bar");
    let replace_all = bounds(&rt, "replace-all");
    assert!(
        replace_all[0] + replace_all[2] <= bar[0] + bar[2] + 1.,
        "replace-all {replace_all:?} overflowed find-bar {bar:?}"
    );
    click(&mut rt, "replacement");
    let replace_el = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("replacement"))
        .unwrap();
    assert!(
        replace_el.focused && replace_el.caret.is_some(),
        "replacement should show caret when focused: focused={} caret={:?}",
        replace_el.focused,
        replace_el.caret
    );
    type_text(&mut rt, "替代");
    assert_eq!(rt.state.replacement.text, "替代");
    click(&mut rt, "sidebar-search");
    type_text(&mut rt, "城市");
    assert_eq!(rt.state.file_query.text, "城市");
    assert_eq!(rt.state.query.text, "标题");
    click(&mut rt, "find-replace-toggle");
    assert!(!rt.state.find_replace_open);
}

#[test]
fn create_category_note_then_move_open_folder() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = launch(dir.path());
    let root = rt.state.current().unwrap().path.clone();
    click(&mut rt, "add");
    click(&mut rt, "new-folder");
    type_text(&mut rt, "笔记分类");
    click(&mut rt, "confirm");
    let category = root.join("笔记分类");
    assert!(category.is_dir(), "{}", rt.state.message);
    click(&mut rt, "empty-new");
    type_text(&mut rt, "日记");
    click(&mut rt, "confirm");
    type_text(&mut rt, "你好，世界");
    rt.state.move_to(&category, &root, "归档");
    click(&mut rt, "save");
    let path = root.join("归档/日记.md");
    assert_eq!(fs::read_to_string(&path).unwrap(), "你好，世界");
    assert_eq!(rt.state.tabs[0].path, path);
    assert_eq!(rt.state.prefs.recent[0], path);
}

#[test]
fn settings_modify_the_two_palettes_independently() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = launch(dir.path());
    click(&mut rt, "settings");
    click(&mut rt, "preference-section-1");
    click(&mut rt, "深色");
    click(&mut rt, "暖纸");
    assert_eq!(rt.state.prefs.ui, 2);
    assert_eq!(rt.state.prefs.paper, 2);
    click(&mut rt, "sheet-close");
    click(&mut rt, "collapse");
    assert!(!rt.state.sidebar);
    click(&mut rt, "sidebar-toggle");
    assert!(rt.state.sidebar);
}

fn context_menu(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap();
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(0.05);
}
#[test]
fn recycle_whole_folder_restore_after_restart_and_guard_conflict() {
    let home = tempfile::tempdir().unwrap();
    let mut rt = launch(home.path());
    let path = rt.state.current().unwrap().children[0].path.clone();
    let note = rt.state.current().unwrap().children[0].papers[0].clone();
    let text = fs::read_to_string(&note).unwrap();
    context_menu(&mut rt, "card-0");
    click(&mut rt, "remove");
    assert!(path.exists());
    click(&mut rt, "confirm-remove");
    assert!(!path.exists(), "{}", rt.state.message);
    assert_eq!(rt.state.prefs.trash.len(), 1);
    drop(rt);
    let mut rt = launch(home.path());
    click(&mut rt, "more");
    click(&mut rt, "trash");
    click(&mut rt, "restore-0");
    assert_eq!(fs::read_to_string(&note).unwrap(), text);
    assert_eq!(rt.state.prefs.trash, vec![]);
    rt.state.trash(&note);
    fs::write(&note, "另一篇").unwrap();
    rt.state.restore(0);
    assert_eq!(fs::read_to_string(&note).unwrap(), "另一篇");
    assert_eq!(
        fs::read_to_string(&rt.state.prefs.trash[0].1).unwrap(),
        text
    );
}
#[test]
fn library_detach_keeps_disk_and_undo_tracks_open_notes() {
    let home = tempfile::tempdir().unwrap();
    let mut rt = launch(home.path());
    let root = rt.state.current().unwrap().path.clone();
    rt.state.trash(&root);
    assert!(root.exists());
    let other = tempfile::tempdir().unwrap();
    let note = other.path().join("草稿.md");
    fs::write(&note, "你好").unwrap();
    rt.state.add(&note);
    rt.state.move_to(&note, other.path(), "新稿");
    assert_eq!(rt.state.tabs[0].path, other.path().join("新稿.md"));
    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.05);
    assert_eq!(rt.state.active, None);
    rt.key(KeyEvent::from(Key::Command('z')));
    rt.frame(0.05);
    assert_eq!(rt.state.tabs[0].path, note);
    context_menu(&mut rt, "root-1");
    click(&mut rt, "forget");
    assert!(rt.state.tabs.is_empty());
    assert_eq!(rt.state.current().unwrap().path, root);
    assert_eq!(fs::read_to_string(note).unwrap(), "你好");
}

#[test]
fn folder_sort_is_local_and_survives_cross_library_moves() {
    let home = tempfile::tempdir().unwrap();
    let mut rt = launch(home.path());
    let root = rt.state.current().unwrap().path.clone();
    context_menu(&mut rt, "card-0");
    click(&mut rt, "cover");
    click(&mut rt, "雾蓝");
    click(&mut rt, "card-0");
    let folder = rt.state.current().unwrap().path.clone();
    click(&mut rt, "more");
    click(&mut rt, "folder-sort");
    click(&mut rt, "最近访问");
    assert_eq!(rt.state.order(&folder), 2);
    assert_eq!(rt.state.order(&root), 0);
    let other = tempfile::tempdir().unwrap();
    rt.state.add(other.path());
    rt.state.move_to(&folder, other.path(), "迁移");
    let new = other.path().join("迁移");
    assert!(new.is_dir(), "{}", rt.state.message);
    let reopened = State::load(home.path().to_owned(), None).unwrap();
    assert_eq!(reopened.order(&new), 2);
    assert!(reopened.prefs.folder_covers.get(&new) == Some(&state::FolderCover::Tint(0)));
    rt.state.undo_move();
    assert!(folder.is_dir());
    assert_eq!(rt.state.order(&folder), 2);
}

fn wait_search(rt: &mut Runtime<State>) {
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(15));
        rt.frame(0.02);
        if !rt.state.results.busy() && rt.find("item-0").is_some() {
            return;
        }
    }
    panic!("search timed out");
}
#[test]
fn workspace_search_includes_drafts_and_replaces_stale_results() {
    let home = tempfile::tempdir().unwrap();
    let mut rt = launch(home.path());
    click(&mut rt, "card-0");
    click(&mut rt, "card-0");
    click(&mut rt, "block-0");
    type_text(&mut rt, "新写的独有片段");
    let note = rt.state.tabs[0].path.clone();
    rt.key(KeyEvent::from(Key::Command('j')));
    rt.frame(0.05);
    type_text(&mut rt, "新写");
    type_text(&mut rt, "的独有片段");
    wait_search(&mut rt);
    assert!(rt.state.results.hits.contains(&note));
    assert_eq!(rt.state.results.hits.len(), 1);
    click(&mut rt, "close-search");
    click(&mut rt, "search");
    type_text(&mut rt, "松林尽头");
    wait_search(&mut rt);
    assert!(!rt.state.results.hits.contains(&note));
    assert_eq!(rt.state.results.hits.len(), 1);
}

#[test]
fn drag_card_to_sidebar_then_follow_and_undo() {
    let home = tempfile::tempdir().unwrap();
    let mut rt = launch(home.path());
    let from = rt.state.current().unwrap().children[0].path.clone();
    let to = rt.state.current().unwrap().children[1].path.clone();
    let dest = to.join(from.file_name().unwrap());
    let (x, y) = rt.find("card-0").unwrap();
    let (u, v) = rt.find("branch-1").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_move(x - 25., y);
    rt.frame(0.05);
    rt.pointer_move(u, v);
    rt.frame(0.05);
    rt.pointer_up(u, v);
    rt.frame(0.05);
    assert!(dest.is_dir(), "{}", rt.state.message);
    assert!(!from.exists());
    click(&mut rt, "branch-0");
    assert_eq!(rt.state.current().unwrap().path, to);
    click(&mut rt, "more");
    click(&mut rt, "undo-move");
    assert!(from.exists());
    assert!(!dest.exists());
}

#[test]
fn empty_click_does_not_change_source_and_append_keeps_newlines() {
    let home = tempfile::tempdir().unwrap();
    let note = home.path().join("新文档.md");
    fs::write(&note, "# 标题\r\n").unwrap();
    let mut tab = editor::Tab::open(&note).unwrap();
    let end = tab.source().len();
    tab.activate(end..end);
    assert!(!tab.dirty());
    tab.key(&KeyEvent::from(Key::Enter));
    tab.edit.insert("第二段");
    assert_eq!(tab.source(), "# 标题\r\n\r\n第二段");
    tab.finish();
    assert_eq!(tab.source(), "# 标题\r\n\r\n第二段");
}

#[test]
fn window_buttons_remain_aligned_and_route_system_actions() {
    let home = tempfile::tempdir().unwrap();
    let mut rt = launch(home.path());
    assert!(!view::TITLEBAR.has_controls());
    let close = rt.find("window-close").unwrap();
    let minimize = rt.find("window-minimize").unwrap();
    let zoom = rt.find("window-zoom").unwrap();
    #[cfg(target_os = "macos")]
    {
        assert!(close.0 < minimize.0 && minimize.0 < zoom.0);
        assert!((zoom.1 - rt.find("add").unwrap().1).abs() < 1.);
        assert!((close.1 - rt.find("collapse").unwrap().1).abs() < 1.);
    }
    #[cfg(not(target_os = "macos"))]
    {
        assert!(minimize.0 < zoom.0 && zoom.0 < close.0);
        assert!((minimize.1 - rt.find("more").unwrap().1).abs() < 1.);
        assert!(rt.find("more").unwrap().0 < minimize.0);
    }
    click(&mut rt, "window-zoom");
    assert!(rt.take_toggle_maximized());
    click(&mut rt, "collapse");
    assert_eq!(rt.find("window-close"), Some(close));
    #[cfg(target_os = "macos")]
    assert!(zoom.0 + 22. < rt.find("sidebar-toggle").unwrap().0);
    click(&mut rt, "window-minimize");
    rt.ignore_minimize("headless test");
    click(&mut rt, "card-0");
    click(&mut rt, "card-0");
    assert_eq!(rt.find("window-zoom"), Some(zoom));
    click(&mut rt, "window-close");
    assert!(rt.take_user_close_request());
}

fn bounds(rt: &Runtime<State>, key: &str) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect
}

fn check_visible_tab(rt: &Runtime<State>) {
    let [x, _, width, _] = bounds(rt, "tabs");
    let [a, _, size, _] = bounds(rt, "active-tab");
    assert!(size > 90. && size < 210., "unexpected tab width {size}");
    assert!(
        a >= x - 1. && a + size <= x + width + 1.,
        "tab {a} + {size} outside {x} + {width}"
    );
    assert!(x + width <= bounds(rt, "编辑")[0]);
    assert!(x >= bounds(rt, "toolbar")[0] - 1.);
}

#[test]
fn overflowing_tabs_scroll_without_moving_controls_and_reveal_selection() {
    let home = tempfile::tempdir().unwrap();
    let notes = home.path().join("Markdown");
    fs::create_dir(&notes).unwrap();
    let mut paths = vec![];
    for i in 0..24 {
        let path = notes.join(format!(
            "{i:02} 多标签窗口尺寸适配和滚动测试 Tab strip long title.md"
        ));
        fs::write(&path, format!("# 第 {i} 篇")).unwrap();
        paths.push(path);
    }
    let mut rt = launch(home.path());
    rt.update(move |s, _| {
        for path in &paths {
            s.go(path);
        }
    });
    rt.frame(0.05);
    rt.frame(0.05);
    assert_eq!(rt.state.active, Some(23));
    check_visible_tab(&rt);
    let controls = bounds(&rt, "save");
    let [x, y, w, h] = bounds(&rt, "tabs");
    let before = bounds(&rt, "active-tab");
    rt.wheel_event(
        rune::WheelEvent::new(0., 100.)
            .at(x + w * 0.5, y + h * 0.5)
            .notch(true),
    );
    for _ in 0..30 {
        rt.frame(1. / 60.);
    }
    let after = bounds(&rt, "active-tab");
    assert!(after[0] > before[0] + 45., "wheel {before:?} -> {after:?}");
    assert_eq!(controls, bounds(&rt, "save"));
    let cycle = |rt: &mut Runtime<State>, shift| {
        let mut event = KeyEvent::from(Key::Tab);
        event.mods.ctrl = true;
        event.mods.shift = shift;
        rt.key(event);
        rt.frame(0.05);
        rt.frame(0.05);
    };
    cycle(&mut rt, false);
    assert_eq!(rt.state.active, Some(0));
    check_visible_tab(&rt);
    let first = bounds(&rt, "tab-0");
    let close = bounds(&rt, "close-0");
    assert!(first[0] + first[2] <= close[0] + 1.);
    assert!(close[0] + close[2] <= bounds(&rt, "tab-1")[0]);
    // At the start the thumb occupies the leading part of the top track.
    rt.pointer_down(x + 20., y + 3.5);
    rt.pointer_move(x + 80., y + 3.5);
    rt.frame(0.05);
    rt.pointer_up(x + 80., y + 3.5);
    rt.frame(0.05);
    assert!(bounds(&rt, "active-tab")[0] < x - 50.);
    assert_eq!(rt.state.active, Some(0));
    assert_eq!(controls, bounds(&rt, "save"));
    cycle(&mut rt, true);
    assert_eq!(rt.state.active, Some(23));
    check_visible_tab(&rt);
    rt.set_viewport((820., 680.), 1.);
    rt.frame(0.05);
    rt.frame(0.05);
    check_visible_tab(&rt);
    click(&mut rt, "close-23");
    assert_eq!(rt.state.active, Some(22));
    check_visible_tab(&rt);
}

#[test]
fn tab_context_menu_closes_right_others_and_copies_path() {
    let home = tempfile::tempdir().unwrap();
    let notes = home.path().join("Markdown");
    fs::create_dir(&notes).unwrap();
    let mut paths = vec![];
    for name in ["a.md", "b.md", "c.md", "d.md"] {
        let path = notes.join(name);
        fs::write(&path, format!("# {name}")).unwrap();
        paths.push(path);
    }
    let mut rt = launch(home.path());
    let opened = paths.clone();
    rt.update(move |s, _| {
        for path in &opened {
            s.go(path);
        }
    });
    rt.frame(0.05);
    assert_eq!(rt.state.tabs.len(), 4);

    let tab_pos = rt.find("tab-1").unwrap();
    context_menu(&mut rt, "tab-1");
    let menu_rect = bounds(&rt, "context-menu");
    assert!(
        (menu_rect[0] - tab_pos.0).abs() < 40. && (menu_rect[1] - tab_pos.1).abs() < 40.,
        "context menu {menu_rect:?} should open near right-click {tab_pos:?}"
    );
    assert!(rt.find("tab-close").is_some());
    assert!(rt.find("tab-close-right").is_some());
    assert!(rt.find("tab-close-others").is_some());
    assert!(rt.find("tab-reveal").is_some());
    assert!(rt.find("tab-copy-path").is_some());
    assert!(rt.find("tab-open-new-window").is_some());

    click(&mut rt, "tab-copy-path");
    assert!(rt.state.message.contains("已复制文件路径"));

    context_menu(&mut rt, "tab-1");
    click(&mut rt, "tab-close-right");
    assert_eq!(rt.state.tabs.len(), 2);
    assert_eq!(rt.state.tabs[0].path, paths[0]);
    assert_eq!(rt.state.tabs[1].path, paths[1]);

    context_menu(&mut rt, "tab-1");
    click(&mut rt, "tab-close-others");
    assert_eq!(rt.state.tabs.len(), 1);
    assert_eq!(rt.state.tabs[0].path, paths[1]);

    context_menu(&mut rt, "tab-0");
    click(&mut rt, "tab-close");
    assert!(rt.state.tabs.is_empty());
    assert_eq!(rt.state.active, None);
}

#[test]
fn live_slash_outline_and_undo_across_paragraphs() {
    let dir = tempfile::tempdir().unwrap();
    let notes = dir.path().join("Markdown");
    fs::create_dir(&notes).unwrap();
    fs::write(notes.join("draft.md"), "").unwrap();
    let mut rt = launch(dir.path());
    click(&mut rt, "card-0");
    click(&mut rt, "源码");
    click(&mut rt, "编辑");
    type_text(&mut rt, "/");
    click(&mut rt, "command-0");
    type_text(&mut rt, "第一节\n\n第二段");
    let original = "# 第一节\n\n第二段";
    assert_eq!(rt.state.tabs[0].source(), original);
    rt.update(|s, _| s.tabs[0].edit.set_selection(5, 16));
    rt.frame(0.05);
    type_text(&mut rt, "合并");
    assert_eq!(rt.state.tabs[0].source(), "# 第合并二段");
    rt.key(KeyEvent::from(Key::Command('z')));
    rt.frame(0.05);
    assert_eq!(rt.state.tabs[0].source(), original);
    let (outline_x, outline_y) = rt.find("outline-mark-0").unwrap();
    rt.pointer_move(outline_x, outline_y);
    rt.frame(0.05);
    assert!(rt.find("outline-popover").is_some());
    click(&mut rt, "outline-pin");
    assert!(rt.state.outline);
    assert!(rt.find("outline-panel").is_some());
    click(&mut rt, "heading-0");
    assert_eq!(rt.state.tabs[0].edit.focus, 11);
    click(&mut rt, "typewriter");
    assert!(rt.state.prefs.writing.typewriter);
    click(&mut rt, "focus-toggle");
    assert!(rt.find("sidebar").is_none());
}

#[test]
fn doc_theme_picker_switches_theme_and_syncs_exports() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = launch(dir.path());
    click(&mut rt, "card-0");
    click(&mut rt, "card-0");
    click(&mut rt, "doc-theme");
    click(&mut rt, "doc-theme-4");
    assert_eq!(rt.state.prefs.paper, 4);
    let theme = rt.state.active_doc_theme();
    assert_eq!(theme.name, "护眼绿");
    let note = rt.state.tabs[0].path.clone();
    let out = dir.path().join("themed.html");
    export::write_html_export_with_theme(&note, "# 标题\n\n正文", &out, false, &theme).unwrap();
    let html = fs::read_to_string(&out).unwrap();
    assert!(html.contains(theme.page));
    assert!(html.contains(theme.accent));
    let pdf_html = quiet_html::render_with_theme(&note, "# 标题\n\n正文", &theme);
    assert!(pdf_html.contains(theme.page));
    assert!(pdf_html.contains(theme.accent));
    let before_size = rt.state.effective_font_size();
    click(&mut rt, "font-larger");
    assert_eq!(rt.state.effective_font_size(), before_size + 1);
    click(&mut rt, "font-smaller");
    assert_eq!(rt.state.effective_font_size(), before_size);
    click(&mut rt, "settings");
    click(&mut rt, "preference-section-2");
    click(&mut rt, "宋体");
    assert_eq!(rt.state.prefs.editor_font, 2);
    click(&mut rt, "font-size-up");
    assert_eq!(rt.state.effective_font_size(), before_size + 1);
    click(&mut rt, "font-size-reset");
    assert_eq!(rt.state.prefs.editor_font_size, None);
}

#[test]
fn outline_minimap_tracks_document_scroll() {
    let home = tempfile::tempdir().unwrap();
    let notes = home.path().join("Markdown");
    fs::create_dir(&notes).unwrap();
    let path = notes.join("长文滚动.md");
    let mut source = String::new();
    for n in 0..32 {
        write!(
            source,
            "# 第 {n} 节\n\n{}\n\n",
            "这一段正文用于验证文章滚动和右侧缩略图联动。".repeat(8)
        )
        .unwrap();
    }
    fs::write(&path, source).unwrap();
    let page_key = format!("page-{}-0", path.display());
    let mut rt = launch(home.path());
    rt.update(|s, _| s.go(&path));
    rt.frame(0.05);
    rt.frame(0.05);

    assert!(rt.find("outline-viewport").is_some());
    let before = rt
        .state
        .outline_scroll
        .get(&path)
        .copied()
        .expect("scroll state should be reported after layout");
    assert!(before.max > 0., "the fixture should overflow the page");
    let mut mark_y = rt
        .elements()
        .into_iter()
        .filter(|element| {
            element
                .key
                .as_deref()
                .is_some_and(|key| key.starts_with("outline-mark-"))
        })
        .map(|element| element.rect[1])
        .collect::<Vec<_>>();
    mark_y.sort_by(f32::total_cmp);
    let gap = mark_y[1] - mark_y[0];
    assert!(
        mark_y
            .windows(2)
            .all(|pair| (pair[1] - pair[0] - gap).abs() < 0.5),
        "outline marks should use even spacing"
    );
    let marker_before = bounds(&rt, "outline-viewport");
    let (page_x, page_y) = rt.find(&page_key).expect("page scroll viewport");
    for _ in 0..8 {
        rt.wheel_event(
            rune::WheelEvent::new(0., -120.)
                .at(page_x, page_y)
                .notch(true),
        );
    }
    for _ in 0..30 {
        rt.frame(1. / 60.);
    }
    let after = rt.state.outline_scroll.get(&path).copied().unwrap();
    let marker_after = bounds(&rt, "outline-viewport");
    assert!(after.offset > before.offset, "scroll state did not advance");
    assert!(
        marker_after[1] > marker_before[1],
        "minimap marker did not move"
    );
}

#[test]
fn version_history_can_restore_a_saved_revision() {
    let home = tempfile::tempdir().unwrap();
    let mut rt = launch(home.path());
    click(&mut rt, "card-0");
    click(&mut rt, "card-0");
    rt.state.prefs.version_history = true;
    click(&mut rt, "block-0");
    type_text(&mut rt, "历史版本");
    click(&mut rt, "save");
    rt.state.tabs[0].change(0..0, "第二次修改");
    rt.frame(0.05);
    click(&mut rt, "save");
    let path = rt.state.tabs[0].path.clone();
    assert_eq!(rt.state.history.list(&path).unwrap().len(), 2);
    click(&mut rt, "more");
    click(&mut rt, "history");
    assert!(rt.find("history-0").is_some());
    click(&mut rt, "history-1");
    assert!(rt.state.tabs[0].dirty());
    assert!(rt.state.message.contains("历史版本已恢复"));
}

#[test]
fn moving_a_note_rebases_local_image_links() {
    let home = tempfile::tempdir().unwrap();
    let notes = home.path().join("Markdown");
    let category = notes.join("分类");
    let assets = notes.join("media.assets");
    fs::create_dir(&notes).unwrap();
    fs::create_dir(&category).unwrap();
    fs::create_dir(&assets).unwrap();
    fs::write(assets.join("picture.png"), [1, 2, 3]).unwrap();
    let note = notes.join("原稿.md");
    fs::write(&note, "# 原稿\n\n![图片](media.assets/picture.png)").unwrap();
    let mut rt = launch(home.path());
    rt.update(|s, _| s.go(&note));
    rt.frame(0.05);
    rt.state.move_to(&note, &category, "新稿");
    let moved = category.join("新稿.md");
    assert_eq!(
        fs::read_to_string(moved).unwrap(),
        "# 原稿\n\n![图片](../media.assets/picture.png)"
    );
}

#[test]
fn composing_chinese_is_not_saved_or_auto_paired() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("draft.md");
    fs::write(&path, "").unwrap();
    let mut tab = editor::Tab::open(&path).unwrap();
    tab.edit
        .ime(&rune::Ime::Preedit("zhong".into(), None, vec![]));
    assert!(!tab.key(&KeyEvent::from(Key::Text("(".into()))));
    assert!(tab.save(&path).is_err());
    tab.edit.ime(&rune::Ime::Commit("中".into()));
    tab.save(&path).unwrap();
    assert_eq!(fs::read_to_string(path).unwrap(), "中");
}

#[test]
fn incremental_paragraph_index_matches_full_parse() {
    let mut text = "中文段落\n\n".repeat(3000);
    text.push_str("## 结尾");
    let mut idx = editor::index::Index::default();
    idx.update(&text, 1);
    text.insert_str(6, "内容");
    idx.update(&text, 2);
    assert_eq!(
        idx.items
            .iter()
            .map(|b| b.range.clone())
            .collect::<Vec<_>>(),
        easy_md_markdown::blocks(&text)
    );
    assert_eq!(idx.items.last().unwrap().title, "结尾");
    assert_eq!(
        idx.characters,
        text.chars().filter(|c| !c.is_whitespace()).count()
    );
}

#[test]
fn table_cell_and_structure_edits_round_trip() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join("Markdown");
    fs::create_dir(&folder).unwrap();
    let path = folder.join("表格.md");
    fs::write(
        &path,
        "# 表格\r\n\r\n| 名称 | 单价 |\r\n| :--- | ---: |\r\n| 茶 | 25 |\r\n\r\n正文",
    )
    .unwrap();
    let mut rt = launch(home.path());
    click(&mut rt, "card-0");
    click(&mut rt, "cell-2-0");
    type_text(&mut rt, "茶|咖啡");
    click(&mut rt, "confirm");
    click(&mut rt, "add-row");
    click(&mut rt, "add-column");
    click(&mut rt, "save");
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("| 茶\\|咖啡 | 25 |   |"), "{saved}");
    assert!(saved.contains("| :--- | ---: | --- |\r\n"));
    assert!(saved.ends_with("|   |   |   |\r\n\r\n正文"));
    click(&mut rt, "table-markdown");
    rt.key(KeyEvent::from(Key::Command('z')));
    rt.frame(0.05);
    assert!(!rt.state.tabs[0].source().contains("新列"));
}

#[test]
fn dropped_images_use_relative_local_copies_and_safe_names() {
    let home = tempfile::tempdir().unwrap();
    let mut rt = launch(home.path());
    click(&mut rt, "card-0");
    click(&mut rt, "card-0");
    let img = home.path().join("测试 [1].png");
    fs::write(&img, include_bytes!("../assets/3.png")).unwrap();
    let path = rt.state.tabs[0].path.clone();
    let before = rt.state.tabs[0].source().to_owned();
    rt.drop_files(vec![img.clone(), img], Some((740., 300.)));
    rt.frame(0.05);
    click(&mut rt, "save");
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.starts_with(&before));
    let pics = easy_md_markdown::image_sources(&saved[before.len()..]);
    assert_eq!(pics.len(), 2, "{saved}");
    assert_ne!(pics[0], pics[1]);
    for src in pics {
        assert!(src.starts_with("media.assets/"));
        assert_eq!(
            fs::read(path.parent().unwrap().join(src)).unwrap(),
            include_bytes!("../assets/3.png")
        );
    }
    click(&mut rt, "more");
    click(&mut rt, "resources");
    assert!(rt.find("asset-0").is_some());
    click(&mut rt, "cleanup-assets");
    assert!(rt.state.message.contains("没有发现未使用资源"));
}

#[test]
fn smart_lists_pairing_and_multiline_indent_preserve_markdown() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("输入.md");
    fs::write(&path, "9. 示例").unwrap();
    let mut t = editor::Tab::open(&path).unwrap();
    t.activate(0..t.source().len());
    t.key(&KeyEvent::from(Key::Enter));
    assert_eq!(t.source(), "9. 示例\n10. ");
    t.key(&KeyEvent::from(Key::Enter));
    assert_eq!(t.source(), "9. 示例\n");
    t.key(&KeyEvent::from(Key::Text("[".into())));
    t.key(&KeyEvent::from(Key::Text("]".into())));
    t.key(&KeyEvent::from(Key::Text(" ".into())));
    assert_eq!(t.source(), "9. 示例\n- [ ] ");
    t.edit.set_selection(0, t.source().len());
    t.key(&KeyEvent::from(Key::Tab));
    assert_eq!(t.source(), "    9. 示例\n    - [ ] ");
    let mut back = KeyEvent::from(Key::Tab);
    back.mods.shift = true;
    t.key(&back);
    assert_eq!(t.source(), "9. 示例\n- [ ] ");
}

#[test]
fn english_language_mode_switches_ui_and_messages() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = launch(dir.path());
    click(&mut rt, "settings");
    click(&mut rt, "English");
    assert_eq!(rt.state.prefs.language, 2);
    assert_eq!(rt.state.lang(), i18n::Lang::En);
    assert_eq!(rt.state.lang().doc_theme_label(0), "Follow UI");
    assert_eq!(rt.state.lang().doc_theme_label(4), "Sage");
    assert!(rt.find("preferences-sheet").is_some());
    assert!(rt.find("settings").is_some());
    click(&mut rt, "sheet-close");
    let note = rt.state.libraries[0].root.path.join("en-test.md");
    fs::write(&note, "# Hello\n\nBody").unwrap();
    rt.state.refresh();
    rt.state.go(&note);
    rt.frame(0.05);
    assert!(rt.find("编辑").is_some());
    assert!(rt.find("doc-theme").is_some());
    rt.state.cleanup_unused_assets(&note);
    assert_eq!(rt.state.message, "No unused assets found");
    click(&mut rt, "settings");
    click(&mut rt, "简体中文");
    assert_eq!(rt.state.prefs.language, 1);
    assert_eq!(rt.state.lang(), i18n::Lang::Zh);
    assert_eq!(rt.state.lang().doc_theme_label(0), "随界面");
    assert!(rt.find("preferences-sheet").is_some());
}

#[test]
fn external_file_created_on_disk_updates_file_list() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = launch(dir.path());
    let root = rt.state.libraries[0].root.path.clone();
    let added = root.join("external-added.md");
    assert!(rt.state.entry(&added).is_none());
    fs::write(&added, "# External Note\n\nCreated outside Easy MD.").unwrap();
    let scanned = easy_md_storage::Library::scan(&root, &rt.state.prefs.recent).unwrap();
    rt.state
        .bg_tx
        .send(state::BgEvent::WatchDone(Some(vec![scanned])))
        .unwrap();
    rt.frame(0.05);
    assert!(rt.state.entry(&added).is_some());
}
