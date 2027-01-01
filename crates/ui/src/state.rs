use crate::editor::{Mode, SearchOptions, Tab};
use easy_md_markdown::{Cover, cover};
use easy_md_storage::{Entry, HistoryStore, Library, create_child, write_text_atomic};
use rune::{Image, ImageCache, TextEdit, Tx};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::mpsc,
    time::Instant,
};

pub enum BgEvent {
    Pdf(crate::preview::Rendered),
    Covers(Vec<(PathBuf, Cover)>),
    AutoSaved {
        path: PathBuf,
        saved_source: String,
        result: io::Result<()>,
    },
    ExportDone(String),
    WatchDone(Option<Vec<Library>>),
}

fn library_tree_snapshot(libraries: &[Library]) -> Vec<(PathBuf, bool)> {
    fn visit(entry: &Entry, out: &mut Vec<(PathBuf, bool)>) {
        out.push((entry.path.clone(), entry.folder));
        for child in &entry.children {
            visit(child, out);
        }
    }
    let mut out = Vec::new();
    for lib in libraries {
        visit(&lib.root, &mut out);
    }
    out
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
pub enum FolderCover {
    Tint(u8),
    Picture(PathBuf),
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "These independent preferences are persisted as separate settings."
)]
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub roots: Vec<PathBuf>,
    pub current: PathBuf,
    pub recent: Vec<PathBuf>,
    pub pins: Vec<PathBuf>,
    pub tabs: Vec<PathBuf>,
    pub trash: Vec<(PathBuf, PathBuf)>,
    pub list: bool,
    pub sort: u8,
    pub folder_covers: HashMap<PathBuf, FolderCover>,
    pub folder_sorts: Vec<(PathBuf, u8)>,
    pub ui: u8,
    pub paper: u8,
    pub solid: bool,
    pub no_motion: bool,
    pub writing: WritingOptions,
    /// 启动时打开的内容。0 表示恢复上次打开的文件和文件夹。
    pub startup: u8,
    /// 菜单和界面语言。0 表示跟随系统。
    pub language: u8,
    /// 打开文件时是否复用当前窗口。
    pub single_window: bool,
    /// 打开文件后将光标移动到文末。
    pub cursor_to_end: bool,
    /// 停止输入后自动保存。
    #[serde(default = "default_true")]
    pub autosave: bool,
    /// 切换标签页时保存当前文件。
    pub save_on_switch: bool,
    /// 退出时恢复未保存的草稿。
    pub restore_drafts: bool,
    /// 保存时保留版本历史。
    pub version_history: bool,
    #[serde(default = "default_version_limit")]
    pub version_limit: u16,
    /// 编辑器字体预设（0=系统默认，1=雅黑，2=宋体，3=楷体，4=等宽）。
    pub editor_font: u8,
    /// 编辑器正文字号（12–32），为空时跟随当前文档主题默认字号。
    pub editor_font_size: Option<u8>,
}

fn default_version_limit() -> u16 {
    40
}

fn default_true() -> bool {
    true
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WritingOptions {
    pub typewriter: bool,
    pub focus_mode: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dialog {
    Welcome,
    Cell(usize, u64, std::ops::Range<usize>),
    New(bool),
    Rename(PathBuf),
    Item(PathBuf),
    Tab(PathBuf),
    Cover(PathBuf),
    Add,
    Options,
    Sort(bool),
    DocTheme,
    Preferences(u8),
    History(PathBuf),
    HistoryPreview(PathBuf, PathBuf),
    Resources(PathBuf),
    Recent,
    Move(PathBuf),
    Root(PathBuf),
    Remove(PathBuf),
    Trash,
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "Window state keeps independent interaction toggles for direct rendering."
)]
pub struct State {
    pub home: PathBuf,
    pub prefs: Settings,
    pub libraries: Vec<Library>,
    canonical_roots: HashMap<PathBuf, PathBuf>,
    pub expanded: HashSet<PathBuf>,
    pub covers: HashMap<PathBuf, Cover>,
    pub images: HashMap<PathBuf, Image>,
    resolved_images: RefCell<HashMap<(PathBuf, String), Option<Image>>>,
    pub math: rune_kit::math::Client,
    pub history: HistoryStore,
    pub cache: Option<std::sync::Arc<ImageCache>>,
    pub pdf_busy: bool,
    pub waker: Option<rune::Waker>,
    pub bg_tx: mpsc::Sender<BgEvent>,
    bg_rx: mpsc::Receiver<BgEvent>,
    watch_in_flight: bool,
    last_watch_check: Instant,
    pub tabs: Vec<Tab>,
    pub active: Option<usize>,
    pub moves: Vec<(PathBuf, PathBuf)>,
    pub outline: bool,
    /// Whether the compact outline rail is currently showing its hover card.
    pub outline_hover: bool,
    /// Scroll position of each open document, used to keep the outline minimap in sync.
    pub outline_scroll: HashMap<PathBuf, OutlineScroll>,
    pub sidebar: bool,
    pub hover: Option<PathBuf>,
    pub dialog: Option<Dialog>,
    pub dialog_history: Vec<(PathBuf, u64)>,
    pub dialog_history_preview: String,
    pub dialog_assets: Vec<easy_md_storage::AssetFile>,
    pub menu_anchor: Option<(f32, f32)>,
    pub name: TextEdit,
    pub searching: bool,
    pub file_query: TextEdit,
    pub workspace_query: TextEdit,
    pub query: TextEdit,
    find_query_revision: u64,
    pub find_replace_open: bool,
    pub find_case_sensitive: bool,
    pub find_whole_word: bool,
    pub find_regular_expression: bool,
    pub results: crate::search::Search,
    pub replacement: TextEdit,
    pub message: String,
    pub custom: Option<easy_md_theme::Palette>,
}

/// The vertical scroll state needed to render the outline minimap's viewport marker.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OutlineScroll {
    pub offset: f32,
    pub max: f32,
    pub viewport: f32,
}

fn load_cover(path: &Path) -> Cover {
    let mut bytes = vec![];
    if let Ok(file) = fs::File::open(path) {
        let _ = file.take(16384).read_to_end(&mut bytes);
    }
    cover(
        &String::from_utf8_lossy(&bytes),
        &path.file_stem().unwrap_or_default().to_string_lossy(),
    )
}

impl State {
    pub fn load(home: PathBuf, initial: Option<PathBuf>) -> io::Result<Self> {
        fs::create_dir_all(&home)?;
        let config = home.join("settings.json");
        let mut prefs: Settings = if config.exists() {
            serde_json::from_slice(&fs::read(config)?)?
        } else {
            Settings {
                // Start new workspaces in the dark dashboard theme.
                ui: 2,
                autosave: default_true(),
                version_limit: default_version_limit(),
                ..Settings::default()
            }
        };
        prefs.roots.retain(|p| p.is_dir());
        let target = initial.map(std::path::absolute).transpose()?;
        if let Some(ref path) = target {
            let root = if path.is_dir() {
                path.as_path()
            } else {
                path.parent().unwrap_or(path)
            };
            if !prefs.roots.iter().any(|r| root.starts_with(r)) {
                prefs.roots.push(root.to_owned());
            }
            root.clone_into(&mut prefs.current);
        }
        let tabs = prefs
            .tabs
            .iter()
            .filter(|p| p.is_file() && prefs.roots.iter().any(|r| p.starts_with(r)))
            .filter_map(|p| Tab::open(p).ok())
            .collect();
        let expanded = prefs.roots.iter().cloned().collect();
        let history = HistoryStore::new(home.join("history"));
        let (bg_tx, bg_rx) = mpsc::channel();
        let mut state = Self {
            home,
            prefs,
            expanded,
            libraries: vec![],
            canonical_roots: HashMap::new(),
            covers: HashMap::new(),
            images: HashMap::new(),
            resolved_images: RefCell::new(HashMap::new()),
            math: rune_kit::math::Client::default(),
            history,
            cache: None,
            pdf_busy: false,
            waker: None,
            bg_tx,
            bg_rx,
            watch_in_flight: false,
            last_watch_check: Instant::now(),
            tabs,
            active: None,
            moves: vec![],
            outline: false,
            outline_hover: false,
            outline_scroll: HashMap::new(),
            sidebar: true,
            hover: None,
            dialog: None,
            dialog_history: vec![],
            dialog_history_preview: String::new(),
            dialog_assets: vec![],
            menu_anchor: None,
            name: TextEdit::new(""),
            searching: false,
            file_query: TextEdit::new(""),
            workspace_query: TextEdit::new(""),
            query: TextEdit::new(""),
            find_query_revision: 0,
            find_replace_open: false,
            find_case_sensitive: false,
            find_whole_word: false,
            find_regular_expression: false,
            results: crate::search::Search::default(),
            replacement: TextEdit::new(""),
            message: String::new(),
            custom: None,
        };
        state.reload()?;
        state.theme();
        if state.libraries.is_empty() {
            state.dialog = Some(Dialog::Welcome);
        }
        if let Some(p) = target
            && !p.is_dir()
        {
            state.go(&p);
        }
        Ok(state)
    }
    pub fn lang(&self) -> crate::i18n::Lang {
        crate::i18n::Lang::from_pref(self.prefs.language)
    }
    pub fn theme(&mut self) {
        let path = self.home.join("theme.json");
        if path.exists() {
            match fs::read(path)
                .map_err(|e| e.to_string())
                .and_then(|s| easy_md_theme::Palette::load(&s))
            {
                Ok(c) => self.custom = Some(c),
                Err(e) => {
                    self.message = format!(
                        "{} · {e}",
                        self.lang().t("主题读取失败", "Failed to load theme")
                    );
                }
            }
        } else {
            self.custom = None;
        }
    }
    pub fn active_doc_theme(&self) -> easy_md_theme::DocTheme {
        let mut theme = easy_md_theme::DocTheme::resolve(self.prefs.paper, self.prefs.ui == 2);
        if let Some(size) = self.prefs.editor_font_size {
            theme.font_size = f32::from(size.clamp(12, 32));
        }
        match self.prefs.editor_font {
            1 => {
                theme.font_family = r#""Microsoft YaHei", "PingFang SC", "Segoe UI", sans-serif"#;
            }
            2 => {
                theme.font_family =
                    r#""Georgia", "Songti SC", "SimSun", "Noto Serif CJK SC", serif"#;
            }
            3 => {
                theme.font_family = r#""KaiTi", "STKaiti", "Kaiti SC", "Georgia", serif"#;
            }
            4 => {
                theme.font_family =
                    r#""Cascadia Mono", "Consolas", "SF Mono", ui-monospace, monospace"#;
            }
            _ => {}
        }
        theme
    }
    pub fn effective_font_size(&self) -> u8 {
        if let Some(size) = self.prefs.editor_font_size {
            return size.clamp(12, 32);
        }
        if let Some(size) = self.custom.as_ref().and_then(|c| c.size) {
            return size.clamp(12, 32);
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "DocTheme font sizes are small positive integers in 12..=32."
        )]
        {
            easy_md_theme::DocTheme::resolve(self.prefs.paper, self.prefs.ui == 2)
                .font_size
                .round() as u8
        }
    }
    pub fn adjust_font_size(&mut self, delta: i8) {
        let current = i16::from(self.effective_font_size());
        let next = (current + i16::from(delta)).clamp(12, 32);
        if let Ok(value) = u8::try_from(next) {
            self.prefs.editor_font_size = Some(value);
            self.persist();
        }
    }
    pub fn persist(&mut self) {
        self.prefs.tabs = self.tabs.iter().map(|t| t.path.clone()).collect();
        let result = serde_json::to_string_pretty(&self.prefs)
            .map_err(io::Error::other)
            .and_then(|data| write_text_atomic(&self.home.join("settings.json"), &data));
        if let Err(e) = result {
            self.message = format!(
                "{} · {e}",
                self.lang().t("设置保存失败", "Failed to save settings")
            );
        }
    }
    pub fn entry(&self, path: &Path) -> Option<&Entry> {
        self.libraries.iter().find_map(|l| l.root.get(path))
    }
    pub fn order(&self, path: &Path) -> u8 {
        self.prefs
            .folder_sorts
            .iter()
            .find(|(p, _)| p == path)
            .map_or(self.prefs.sort, |(_, n)| *n)
    }
    pub fn ordered<'a>(&self, folder: &'a Entry) -> Vec<&'a Entry> {
        let mut nodes: Vec<_> = folder.children.iter().collect();
        match self.order(&folder.path) {
            1 => nodes.sort_by_key(|e| std::cmp::Reverse(e.modified)),
            2 => nodes.sort_by_key(|e| {
                self.prefs
                    .recent
                    .iter()
                    .position(|q| q.starts_with(&e.path))
                    .unwrap_or(usize::MAX)
            }),
            3 => nodes.sort_by_key(|e| std::cmp::Reverse(e.created)),
            4 => nodes.sort_by_cached_key(|e| e.name().to_lowercase()),
            _ => {}
        }
        nodes
    }
    pub fn current(&self) -> Option<&Entry> {
        self.entry(&self.prefs.current)
            .or_else(|| self.libraries.first().map(|l| &l.root))
    }
    pub fn reload(&mut self) -> io::Result<()> {
        if self.prefs.roots.is_empty() {
            self.libraries.clear();
            self.canonical_roots.clear();
            self.covers.clear();
            self.images.clear();
            self.resolved_images.borrow_mut().clear();
            self.results = crate::search::Search::default();
            return Ok(());
        }
        let mut libraries = vec![];
        for root in &self.prefs.roots {
            match Library::scan(root, &self.prefs.recent) {
                Ok(l) => {
                    if !l.skipped.is_empty() {
                        let count = l.skipped.len();
                        self.message = if self.lang().is_en() {
                            format!(
                                "Skipped {count} inaccessible {}",
                                if count == 1 { "item" } else { "items" }
                            )
                        } else {
                            format!("跳过 {count} 个无权访问的项目")
                        };
                    }
                    libraries.push(l);
                }
                Err(e) => self.message = e.to_string(),
            }
        }
        if libraries.is_empty() {
            return Err(io::Error::other(self.lang().t(
                "无法读取 Markdown 工作区",
                "Unable to read Markdown workspace",
            )));
        }
        self.canonical_roots = libraries
            .iter()
            .filter_map(|lib| {
                lib.root
                    .path
                    .canonicalize()
                    .ok()
                    .map(|canon| (lib.root.path.clone(), canon))
            })
            .collect();
        self.libraries = libraries;
        if !self.entry(&self.prefs.current).is_some_and(|e| e.folder) {
            self.prefs.current = self.libraries[0].root.path.clone();
        }
        self.expanded
            .extend(self.prefs.current.ancestors().map(Path::to_owned));
        self.results = crate::search::Search::default();
        self.covers.clear();
        self.resolved_images.borrow_mut().clear();
        self.last_watch_check = Instant::now();
        self.load_covers();
        Ok(())
    }
    fn apply_watched_libraries(&mut self, libraries: Vec<Library>) {
        self.canonical_roots = libraries
            .iter()
            .filter_map(|lib| {
                lib.root
                    .path
                    .canonicalize()
                    .ok()
                    .map(|canon| (lib.root.path.clone(), canon))
            })
            .collect();
        self.libraries = libraries;
        if !self.entry(&self.prefs.current).is_some_and(|e| e.folder) {
            self.prefs.current = self.libraries[0].root.path.clone();
        }
        self.expanded
            .extend(self.prefs.current.ancestors().map(Path::to_owned));
        self.load_covers();
    }
    fn load_covers(&mut self) {
        let Some(current) = self.current() else {
            return;
        };
        let paths: Vec<_> = current
            .children
            .iter()
            .filter_map(|e| e.papers.first().cloned())
            .collect();
        let mut missing = Vec::new();
        for path in paths {
            if let Some(tab) = self.tabs.iter().find(|t| t.path == path && t.dirty()) {
                let card = cover(
                    tab.source(),
                    &path.file_stem().unwrap_or_default().to_string_lossy(),
                );
                self.covers.insert(path, card);
            } else if !self.covers.contains_key(&path) {
                missing.push(path);
            }
        }
        if !missing.is_empty() {
            if let Some(waker) = self.waker.clone() {
                let tx = self.bg_tx.clone();
                std::thread::spawn(move || {
                    let loaded = missing
                        .into_iter()
                        .map(|path| {
                            let card = load_cover(&path);
                            (path, card)
                        })
                        .collect();
                    let _ = tx.send(BgEvent::Covers(loaded));
                    waker();
                });
            } else {
                for path in missing {
                    let card = load_cover(&path);
                    self.covers.insert(path, card);
                }
            }
        }
        self.load_images();
    }
    pub fn set_cover(&mut self, path: &Path, choice: Option<FolderCover>) {
        if let Some(cover) = choice {
            self.prefs.folder_covers.insert(path.to_owned(), cover);
        } else {
            self.prefs.folder_covers.remove(path);
        }
        self.dialog = None;
        self.load_images();
        self.persist();
    }
    pub fn load_images(&mut self) {
        let Some(cache) = self.cache.as_ref() else {
            return;
        };
        self.images.clear();
        for (folder, choice) in &self.prefs.folder_covers {
            if folder.parent() == Some(&self.prefs.current)
                && let FolderCover::Picture(file) = choice
                && file.is_file()
            {
                self.images
                    .insert(folder.clone(), cache.file(file.clone(), 800., 1.));
            }
        }
        for (p, c) in &self.covers {
            if let Some(src) = &c.image
                && let Some(image) = self.image(p, src)
            {
                self.images.insert(p.clone(), image);
            }
        }
    }
    pub fn clear_image_resolution_cache(&self) {
        self.resolved_images.borrow_mut().clear();
    }
    pub fn image(&self, path: &Path, src: &str) -> Option<Image> {
        let key = (path.to_owned(), src.to_owned());
        if let Some(cached) = self.resolved_images.borrow().get(&key) {
            return cached.clone();
        }
        let resolved = self.resolve_image(path, src);
        self.resolved_images
            .borrow_mut()
            .insert(key, resolved.clone());
        resolved
    }
    fn resolve_image(&self, path: &Path, src: &str) -> Option<Image> {
        if src.contains(':') || src.starts_with(['\\', '/']) {
            return None;
        }
        let root = &self
            .libraries
            .iter()
            .find(|lib| path.starts_with(&lib.root.path))?
            .root
            .path;
        let canonical_root = self
            .canonical_roots
            .get(root)
            .cloned()
            .or_else(|| root.canonicalize().ok())?;
        let file = path
            .parent()?
            .join(src.replace("%20", " "))
            .canonicalize()
            .ok()?;
        if !file.starts_with(canonical_root) || !file.is_file() {
            return None;
        }
        Some(self.cache.as_ref()?.file(file, 800., 1.))
    }
    pub fn refresh(&mut self) {
        if let Err(e) = self.reload() {
            self.message = e.to_string();
        }
    }
    pub fn add(&mut self, path: &Path) {
        let root = if path.is_dir() {
            path
        } else {
            path.parent().unwrap_or(path)
        };
        if !self.prefs.roots.iter().any(|r| root.starts_with(r)) {
            self.prefs.roots.push(root.to_owned());
        }
        self.refresh();
        self.go(path);
    }
    pub fn go(&mut self, path: &Path) {
        self.dialog = None;
        self.searching = false;
        self.hover = None;
        self.message.clear();
        if path.is_dir() {
            self.active = None;
            self.expanded.extend(path.ancestors().map(Path::to_owned));
            path.clone_into(&mut self.prefs.current);
            if self.entry(path).is_some_and(|e| e.folder) {
                self.load_covers();
            } else {
                self.refresh();
            }
        } else {
            let i = if let Some(i) = self.tabs.iter().position(|t| t.path == path) {
                i
            } else {
                match Tab::open(path) {
                    Ok(t) => {
                        self.tabs.push(t);
                        self.tabs.len() - 1
                    }
                    Err(e) => {
                        self.message =
                            format!("{} · {e}", self.lang().t("打开失败", "Failed to open"));
                        return;
                    }
                }
            };
            self.active = Some(i);
            self.request_pdf();
            path.parent()
                .unwrap_or(path)
                .clone_into(&mut self.prefs.current);
            self.expanded
                .extend(self.prefs.current.ancestors().map(Path::to_owned));
            self.prefs.recent.retain(|p| p != path);
            self.prefs.recent.insert(0, path.to_owned());
            self.prefs.recent.truncate(30);
        }
        self.persist();
    }
    pub fn save(&mut self, i: usize, as_new: bool) -> bool {
        if self.tabs[i].pdf.is_some() {
            return !as_new;
        }
        let mut target = self.tabs[i].path.clone();
        if as_new {
            let Some(p) = rfd::FileDialog::new()
                .add_filter("Markdown", &["md"])
                .set_file_name(target.file_name().unwrap_or_default().to_string_lossy())
                .save_file()
            else {
                return false;
            };
            if self
                .tabs
                .iter()
                .enumerate()
                .any(|(j, t)| j != i && t.path == p)
            {
                self.message = self
                    .lang()
                    .t(
                        "目标已在其他标签中打开",
                        "Destination is already open in another tab",
                    )
                    .into();
                return false;
            }
            target = p;
        }
        match self.tabs[i].save(&target) {
            Ok(()) => {
                self.message.clear();
                let source = self.tabs[i].saved_source().to_owned();
                self.record_history(&target, &source);
                if as_new {
                    self.add(&target);
                }
                true
            }
            Err(e) => {
                self.message = format!("{} · {e}", self.lang().t("保存失败", "Failed to save"));
                false
            }
        }
    }
    fn record_history(&mut self, path: &Path, source: &str) {
        if !self.prefs.version_history {
            return;
        }
        if let Err(e) = self.history.snapshot(path, source).and_then(|_| {
            self.history
                .prune(path, usize::from(self.prefs.version_limit))
        }) {
            self.message = format!(
                "{} · {e}",
                self.lang()
                    .t("版本历史保存失败", "Failed to save version history")
            );
        }
    }
    pub fn restore_history(&mut self, path: &Path, snapshot: &Path) {
        let l = self.lang();
        let source = match fs::read_to_string(snapshot) {
            Ok(source) => source,
            Err(e) => {
                self.message = format!(
                    "{} · {e}",
                    l.t("历史版本读取失败", "Failed to read revision")
                );
                return;
            }
        };
        if let Some(i) = self.tabs.iter().position(|tab| tab.path == path) {
            self.tabs[i].restore_source(&source);
            self.active = Some(i);
            self.dialog = None;
            self.message = l
                .t(
                    "历史版本已恢复到草稿，请保存以写入文件",
                    "Revision restored to draft. Save to write to disk.",
                )
                .into();
        }
    }
    pub fn cleanup_unused_assets(&mut self, path: &Path) {
        let l = self.lang();
        let assets = match easy_md_storage::list_assets(path) {
            Ok(assets) => assets,
            Err(e) => {
                self.message = format!("{} · {e}", l.t("资源扫描失败", "Failed to scan assets"));
                return;
            }
        };
        if assets.is_empty() {
            self.dialog_assets.clear();
            self.message = l.t("没有发现未使用资源", "No unused assets found").into();
            return;
        }
        let source = self.tabs.iter().find(|tab| tab.path == path).map_or_else(
            || fs::read_to_string(path).unwrap_or_default(),
            |tab| tab.source().to_owned(),
        );
        let mut image_refs = easy_md_markdown::image_sources(&source);
        if let Some(parent) = path.parent()
            && let Ok(entries) = fs::read_dir(parent)
        {
            for entry in entries.flatten() {
                let sibling = entry.path();
                if sibling == path
                    || !sibling.is_file()
                    || !sibling.extension().is_some_and(|extension| {
                        extension.eq_ignore_ascii_case("md")
                            || extension.eq_ignore_ascii_case("markdown")
                    })
                {
                    continue;
                }
                if let Ok(text) = fs::read_to_string(sibling) {
                    image_refs.extend(easy_md_markdown::image_sources(&text));
                }
            }
        }
        let referenced = assets
            .iter()
            .filter(|asset| {
                image_refs.iter().any(|reference| {
                    !reference.contains(':')
                        && !reference.starts_with(['/', '\\'])
                        && path.parent().is_some_and(|parent| {
                            parent.join(reference.replace("%20", " ")) == asset.path
                        })
                })
            })
            .map(|asset| asset.path.clone())
            .collect::<Vec<_>>();
        match easy_md_storage::remove_unused_assets(path, &referenced) {
            Ok(removed) => {
                self.clear_image_resolution_cache();
                self.dialog_assets = easy_md_storage::list_assets(path).unwrap_or_default();
                self.message = if removed.is_empty() {
                    l.t("没有发现未使用资源", "No unused assets found").into()
                } else if l.is_en() {
                    let count = removed.len();
                    format!(
                        "Removed {count} unused {}",
                        if count == 1 { "asset" } else { "assets" }
                    )
                } else {
                    format!("已清理 {} 个未使用资源", removed.len())
                };
            }
            Err(e) => {
                self.message =
                    format!("{} · {e}", l.t("资源清理失败", "Failed to clean up assets"));
            }
        }
    }
    pub fn flush(&mut self) -> bool {
        for i in 0..self.tabs.len() {
            if !self.save(i, false) {
                self.active = Some(i);
                return false;
            }
        }
        self.persist();
        true
    }
    pub fn close_tabs_to_right(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        let target = self.tabs[index].path.clone();
        for j in (index + 1..self.tabs.len()).rev() {
            if !self.save(j, false) {
                self.active = Some(j);
                return;
            }
            self.tabs.remove(j);
        }
        if let Some(pos) = self.tabs.iter().position(|t| t.path == target)
            && self.active.is_some_and(|a| a >= self.tabs.len())
        {
            self.active = Some(pos);
        }
        self.dialog = None;
        self.persist();
    }
    pub fn close_other_tabs(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        let target = self.tabs[index].path.clone();
        for j in (0..self.tabs.len()).rev() {
            if j == index {
                continue;
            }
            if !self.save(j, false) {
                self.active = Some(j);
                return;
            }
            self.tabs.remove(j);
        }
        self.active = self.tabs.iter().position(|t| t.path == target);
        self.dialog = None;
        self.persist();
    }
    pub fn open_in_new_window(&mut self, path: &Path) {
        self.dialog = None;
        match std::env::current_exe().and_then(|exe| {
            std::process::Command::new(exe)
                .arg(path)
                .spawn()
                .map(|_| ())
        }) {
            Ok(()) => {}
            Err(e) => {
                self.message = format!(
                    "{} · {e}",
                    self.lang()
                        .t("无法在新窗口打开", "Unable to open in new window")
                );
            }
        }
    }
    pub fn close(&mut self, i: usize) {
        if !self.save(i, false) {
            return;
        }
        self.tabs.remove(i);
        if self.active == Some(i) && !self.tabs.is_empty() {
            let next = i.min(self.tabs.len() - 1);
            self.go(&self.tabs[next].path.clone());
            return;
        }
        self.active = self
            .active
            .filter(|&a| a != i)
            .map(|a| if a > i { a - 1 } else { a });
        if self.active.is_none() {
            self.load_covers();
        }
        self.persist();
    }
    pub fn prompt(&mut self, dlg: Dialog, tx: &mut Tx) {
        self.message.clear();
        self.menu_anchor = None;
        self.name = TextEdit::new(if let Dialog::Cell(i, _, range) = &dlg {
            self.tabs[*i].source()[range.clone()].to_owned()
        } else if let Dialog::Rename(p) = &dlg {
            self.entry(p).map_or_default(easy_md_storage::Entry::name)
        } else {
            String::new()
        });
        if matches!(dlg, Dialog::Cell(..) | Dialog::Rename(_) | Dialog::New(_)) {
            self.name.set_selection(0, self.name.text.len());
            tx.focus_when_shown("name", true);
        }
        self.populate_dialog_cache(&dlg);
        self.dialog = Some(dlg);
    }
    fn populate_dialog_cache(&mut self, dlg: &Dialog) {
        match dlg {
            Dialog::History(path) => {
                let snapshots = self.history.list(path).unwrap_or_default();
                self.dialog_history = snapshots
                    .into_iter()
                    .map(|snapshot| {
                        let size = fs::metadata(&snapshot).map_or(0, |meta| meta.len());
                        (snapshot, size)
                    })
                    .collect();
            }
            Dialog::HistoryPreview(_, snapshot) => {
                self.dialog_history_preview = fs::read_to_string(snapshot).unwrap_or_default();
            }
            Dialog::Resources(path) => {
                self.dialog_assets = easy_md_storage::list_assets(path).unwrap_or_default();
            }
            _ => {}
        }
    }
    pub fn open_history_preview(&mut self, path: PathBuf, snapshot: PathBuf) {
        let dlg = Dialog::HistoryPreview(path, snapshot);
        self.populate_dialog_cache(&dlg);
        self.dialog = Some(dlg);
    }
    pub fn open_history_dialog(&mut self, path: PathBuf) {
        let dlg = Dialog::History(path);
        self.populate_dialog_cache(&dlg);
        self.dialog = Some(dlg);
    }
    pub fn prompt_at(&mut self, dlg: Dialog, pos: (f32, f32), tx: &mut Tx) {
        self.prompt(dlg, tx);
        self.menu_anchor = Some(pos);
    }
    pub fn submit(&mut self, tx: &mut Tx) {
        let name = self.name.text.clone();
        match self.dialog.clone() {
            Some(Dialog::Cell(i, rev, range)) => {
                if self.active != Some(i) || self.tabs[i].edit.content_revision() != rev {
                    self.message = self
                        .lang()
                        .t(
                            "表格已更改，请重新选择单元格",
                            "Table has changed, please select the cell again",
                        )
                        .into();
                    return;
                }
                let tab = &mut self.tabs[i];
                tab.change(range, &crate::view::table::escape_cell(&name));
                tab.finish();
                self.dialog = None;
                tx.blur();
            }
            Some(Dialog::New(dir)) => match create_child(&self.prefs.current, &name, dir) {
                Ok(path) => {
                    self.refresh();
                    self.go(&path);
                    if !dir {
                        tx.focus_when_shown("body", false);
                    }
                }
                Err(e) => self.message = e.to_string(),
            },
            Some(Dialog::Rename(path)) => {
                if let Some(parent) = path.parent() {
                    self.move_to(&path, parent, &name);
                }
            }
            _ => {}
        }
    }
    pub fn search(&mut self, tx: &mut Tx) {
        if self.active.is_some_and(|i| self.tabs[i].pdf.is_some()) {
            return;
        }
        self.searching = !self.searching;
        self.dialog = None;
        if self.active.is_some() {
            self.query = TextEdit::new("");
            self.find_query_revision = self.query.content_revision();
            self.replacement = TextEdit::new("");
            self.find_replace_open = false;
            if self.searching {
                self.query.focused = true;
                tx.focus_when_shown_in("find-bar", "query", true);
                tx.request_poll();
            }
        } else {
            self.workspace_query = TextEdit::new("");
            if self.searching {
                self.workspace_query.focused = true;
                tx.focus_when_shown_in("find-bar", "query", true);
                tx.request_poll();
            }
        }
    }
    pub fn find(&mut self, all: bool) {
        self.find_direction(all, true);
    }
    pub fn find_previous(&mut self) {
        self.find_direction(false, false);
    }
    pub fn search_options(&self) -> SearchOptions {
        SearchOptions {
            case_sensitive: self.find_case_sensitive,
            whole_word: self.find_whole_word,
            regular_expression: self.find_regular_expression,
        }
    }
    pub fn find_status(&self) -> Option<(usize, usize)> {
        let i = self.active?;
        if self.query.text.is_empty() {
            return None;
        }
        let hits = self.tabs[i].find_matches(&self.query.text, self.search_options());
        let start = self.tabs[i].edit.anchor.min(self.tabs[i].edit.focus);
        let end = self.tabs[i].edit.anchor.max(self.tabs[i].edit.focus);
        let current = hits
            .iter()
            .position(|r| r.start == start && r.end == end)
            .map_or(0, |idx| idx + 1);
        Some((current, hits.len()))
    }
    pub fn find_direction(&mut self, all: bool, forward: bool) {
        let options = self.search_options();
        if let Some(i) = self.active {
            let n = self.tabs[i].search_with_options(
                &self.query.text,
                all.then_some(&self.replacement.text),
                options,
                forward,
            );
            if all {
                self.message = if self.lang().is_en() {
                    format!(
                        "Replaced {n} {}",
                        if n == 1 { "occurrence" } else { "occurrences" }
                    )
                } else {
                    format!("已替换 {n} 处")
                };
            }
        }
    }
    fn find_incremental(&mut self) {
        let options = self.search_options();
        if let Some(i) = self.active {
            self.tabs[i].search_incremental(&self.query.text, options);
        }
    }
    pub fn toggle_find_case(&mut self) {
        self.find_case_sensitive = !self.find_case_sensitive;
        self.find_incremental();
    }
    pub fn toggle_find_replace(&mut self) {
        self.find_replace_open = !self.find_replace_open;
    }
    pub fn replace_current(&mut self) {
        let options = self.search_options();
        if let Some(i) = self.active {
            let replaced = self.tabs[i].replace_current_with_options(
                &self.query.text,
                &self.replacement.text,
                options,
            );
            if replaced {
                self.tabs[i].search_with_options(&self.query.text, None, options, true);
            } else {
                self.message = self
                    .lang()
                    .t("没有可替换的匹配", "No matches to replace")
                    .into();
            }
        }
    }
    pub fn toggle_find_word(&mut self) {
        self.find_whole_word = !self.find_whole_word;
        self.find_incremental();
    }
    pub fn toggle_find_regex(&mut self) {
        self.find_regular_expression = !self.find_regular_expression;
        self.find_incremental();
    }
    pub fn mode(&mut self, m: Mode, tx: &mut Tx) {
        if let Some(i) = self.active {
            self.tabs[i].switch(m);
            if self.tabs[i].editing {
                tx.focus_when_shown("body", false);
            }
        }
    }
    fn drain_background_events(&mut self) -> bool {
        let mut redraw = false;
        let mut covers_updated = false;
        while let Ok(event) = self.bg_rx.try_recv() {
            match event {
                BgEvent::Pdf(rendered) => {
                    redraw = true;
                    self.receive_pdf(rendered);
                }
                BgEvent::Covers(loaded) => {
                    redraw = true;
                    for (path, card) in loaded {
                        self.covers.entry(path).or_insert(card);
                    }
                    covers_updated = true;
                }
                BgEvent::AutoSaved {
                    path,
                    saved_source,
                    result,
                } => {
                    redraw = true;
                    match result {
                        Ok(()) => {
                            if let Some(tab) = self.tabs.iter_mut().find(|t| t.path == path) {
                                tab.mark_saved(saved_source);
                            }
                        }
                        Err(e) => {
                            self.message = format!(
                                "{} · {e}",
                                self.lang().t("自动保存失败", "Auto-save failed")
                            );
                        }
                    }
                }
                BgEvent::ExportDone(msg) => {
                    redraw = true;
                    self.message = msg;
                }
                BgEvent::WatchDone(changed) => {
                    self.watch_in_flight = false;
                    if let Some(libraries) = changed
                        && !libraries.is_empty()
                    {
                        self.apply_watched_libraries(libraries);
                        redraw = true;
                    }
                }
            }
        }
        if covers_updated {
            self.load_images();
        }
        redraw
    }
    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        let now = Instant::now();
        let mut redraw =
            self.drain_background_events() | self.poll_search(now, tx) | self.math.changed();
        self.request_pdf();
        if self.searching && self.active.is_some() {
            let revision = self.query.content_revision();
            if revision != self.find_query_revision {
                self.find_query_revision = revision;
                self.find_incremental();
                redraw = true;
            }
        }
        for i in 0..self.tabs.len() {
            if let Some(pdf) = &mut self.tabs[i].pdf {
                if self.active != Some(i) {
                    pdf.frame = None;
                }
                continue;
            }
            if self.prefs.autosave {
                if let Some(waker) = self.waker.clone() {
                    if let Some((path, expected, content)) = self.tabs[i].take_autosave_request(now)
                    {
                        let bg_tx = self.bg_tx.clone();
                        let record_history = self.prefs.version_history;
                        let version_limit = usize::from(self.prefs.version_limit);
                        let history_root = self.home.join("history");
                        let conflict_msg = self.lang().t(
                            "磁盘文件已更改，按 Ctrl+Shift+S 另存为以保留修改",
                            "File changed on disk. Press Ctrl+Shift+S to Save As and keep your edits.",
                        );
                        std::thread::spawn(move || {
                            let result = easy_md_storage::read_text(&path).and_then(|disk| {
                                if disk != expected {
                                    return Err(io::Error::other(conflict_msg));
                                }
                                write_text_atomic(&path, &content)?;
                                if record_history {
                                    let store = HistoryStore::new(history_root);
                                    let _ = store
                                        .snapshot(&path, &content)
                                        .and_then(|_| store.prune(&path, version_limit));
                                }
                                Ok(())
                            });
                            let _ = bg_tx.send(BgEvent::AutoSaved {
                                path,
                                saved_source: content,
                                result,
                            });
                            waker();
                        });
                    }
                } else {
                    match self.tabs[i].autosave(now) {
                        Ok(saved) => {
                            redraw |= saved;
                            if saved {
                                let path = self.tabs[i].path.clone();
                                let source = self.tabs[i].saved_source().to_owned();
                                self.record_history(&path, &source);
                            }
                        }
                        Err(e) => {
                            self.message = format!(
                                "{} · {e}",
                                self.lang().t("自动保存失败", "Auto-save failed")
                            );
                            redraw = true;
                        }
                    }
                }
            }
            if let Some(due) = self.tabs[i].due {
                tx.wake_after(due.saturating_duration_since(now));
            }
        }
        self.poll_workspace_watch(now, tx);
        redraw
    }
    fn poll_workspace_watch(&mut self, now: Instant, tx: &mut Tx) {
        const WATCH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(2);
        if self.prefs.roots.is_empty() || self.waker.is_none() {
            return;
        }
        let elapsed = now.saturating_duration_since(self.last_watch_check);
        if !self.watch_in_flight && elapsed >= WATCH_INTERVAL {
            self.last_watch_check = now;
            self.watch_in_flight = true;
            let roots = self.prefs.roots.clone();
            let recent = self.prefs.recent.clone();
            let expected = library_tree_snapshot(&self.libraries);
            let bg_tx = self.bg_tx.clone();
            if let Some(waker) = self.waker.clone() {
                std::thread::spawn(move || {
                    let scanned: Vec<Library> = roots
                        .iter()
                        .filter_map(|root| Library::scan(root, &recent).ok())
                        .collect();
                    let changed =
                        !scanned.is_empty() && library_tree_snapshot(&scanned) != expected;
                    let payload = changed.then_some(scanned);
                    let _ = bg_tx.send(BgEvent::WatchDone(payload));
                    if changed {
                        waker();
                    }
                });
            }
            tx.wake_after(WATCH_INTERVAL);
        } else {
            tx.wake_after(
                WATCH_INTERVAL
                    .saturating_sub(elapsed)
                    .max(std::time::Duration::from_millis(250)),
            );
        }
    }
}
