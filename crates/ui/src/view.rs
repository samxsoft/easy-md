mod icons;
mod library;
mod media;
mod outline;
mod panels;
mod preview;
pub(crate) mod table;
mod tabs;
mod titlebar;
mod writing;
use crate::{
    editor::Mode,
    i18n::Lang,
    state::{Dialog, State},
};
use easy_md_storage::Entry;
use easy_md_theme::{DocTheme, dark_theme, light_theme};
use icons::{
    APP_MARK, CLOSE, DOWN, FOLDER, GRID, LIST, MD_FILE, MORE, OPEN_FOLDER, PANEL, PDF_FILE, PLUS,
    RIGHT, SAVE, SEARCH, SETTINGS,
};
use rune::{
    Color, Cx, El, Icon, ScrollSpec, TextStyle, Tx, col, el, hex, icon, row, spacer, text,
    text_input,
};
use std::path::PathBuf;
pub(super) use titlebar::TITLEBAR;

const SCROLL: ScrollSpec = ScrollSpec {
    stick_bottom: false,
};
fn color(v: &str) -> Color {
    hex(v).unwrap_or(Color::BLACK)
}

#[derive(Clone, Copy)]
struct Paint {
    dark: bool,
    bg: Color,
    ink: Color,
    muted: Color,
    accent: Color,
    hover: Color,
    line: Color,
    horizon: Color,
    glass: Color,
    back: Color,
    paper: Color,
    page: Color,
    body: Color,
    doc_heading: Color,
    doc_accent: Color,
    size: f32,
    line_height: f32,
    max_width: f32,
    font_preset: u8,
    lang: Lang,
    night: bool,
    blur: f32,
}

impl Paint {
    pub(super) fn editor_family(self) -> rune::tok::Family {
        match self.font_preset {
            1 => rune::tok::Family::Named("Microsoft YaHei, PingFang SC, Segoe UI"),
            2 => rune::tok::Family::Named("Georgia, Songti SC, SimSun, Noto Serif CJK SC"),
            3 => rune::tok::Family::Named("KaiTi, STKaiti, Kaiti SC, Georgia"),
            4 => rune::tok::Family::SystemMono,
            _ => rune::tok::Family::Sans,
        }
    }
    fn new(s: &State, system: bool) -> Self {
        let dark = match s.prefs.ui {
            1 => false,
            2 => true,
            _ => system,
        };
        let doc = DocTheme::resolve(s.prefs.paper, dark);
        let night = doc.dark;
        let theme = if dark { dark_theme() } else { light_theme() };
        let pair = |day: &str, night: &str| color(if dark { night } else { day });
        let ink = color(&theme.colors.ink);
        let mut p = Self {
            dark,
            ink,
            night,
            bg: pair("#edf2ec", "#060b16"),
            muted: ink.alpha(0.62),
            hover: ink.alpha(0.065),
            line: ink.alpha(0.10),
            horizon: pair("#8bc7ff", "#2f4564"),
            glass: pair("#edf2ec", "#060b16"),
            back: pair("#e3e4e6", "#333842"),
            paper: pair("#ffffff", "#282e37"),
            accent: pair("#0968cd", "#75b9ff"),
            blur: if s.prefs.solid {
                0.
            } else {
                f32::from(theme.sidebar.blur)
            },
            page: color(doc.page),
            body: color(doc.body),
            doc_heading: color(doc.heading),
            doc_accent: color(doc.accent),
            size: doc.font_size,
            line_height: doc.line_height,
            max_width: doc.max_width,
            font_preset: s.prefs.editor_font,
            lang: s.lang(),
        };
        // The dark preset uses a calm midnight-slate palette with cool blue accents.
        if dark {
            p.bg = color("#080e1a");
            p.ink = color("#eaf1ff");
            p.muted = color("#8fa2c0");
            p.hover = color("#ffffff").alpha(0.075);
            p.line = color("#2b3b54").alpha(0.68);
            p.horizon = color("#162b49");
            p.glass = color("#0c1526");
            p.back = color("#111d32");
            p.paper = color("#111c30");
            p.accent = color("#60a5fa");
        } else {
            p.glass = color("#e6ede6");
        }
        if let Some(c) = &s.custom {
            if let Some(v) = &c.sidebar {
                p.glass = color(v);
                p.horizon = p.glass;
            }
            if let Some(v) = &c.accent {
                p.accent = color(v);
                p.doc_accent = p.accent;
            }
            if let Some(v) = &c.page {
                p.page = color(v);
            }
            if let Some(v) = &c.text {
                p.body = color(v);
                p.doc_heading = p.body;
            }
            if let Some(v) = c.size {
                p.size = f32::from(v);
            }
        }
        if let Some(size) = s.prefs.editor_font_size {
            p.size = f32::from(size.clamp(12, 32));
        }
        p
    }
    fn label(self, value: impl Into<String>, size: f32, weight: f32) -> El {
        text(value.into())
            .font(TextStyle::new(size, weight))
            .color(self.ink)
            .max_lines(1)
    }
    fn tool(
        self,
        key: &str,
        tip: &str,
        glyph: &'static Icon,
        action: impl Fn(&mut State, &mut Tx) + 'static,
    ) -> El {
        el().key(key.to_owned())
            .role("button")
            .focusable(true)
            .label(tip.to_owned())
            .help(tip.to_owned())
            .size(32., 32.)
            .center()
            .radius(9.)
            .hover(self.hover)
            .hover_scale(1.04)
            .on_press(action)
            .child(icon(glyph, 18.).color(self.ink))
    }
    fn button(
        self,
        key: &str,
        label: &str,
        on: bool,
        action: impl Fn(&mut State, &mut Tx) + 'static,
    ) -> El {
        row()
            .key(key.to_owned())
            .role("button")
            .focusable(true)
            .label(label.to_owned())
            .px(10.)
            .h(30.)
            .center()
            .radius(8.)
            .fill(if on {
                self.accent.alpha(0.14)
            } else {
                self.ink.alpha(0.)
            })
            .hover(self.hover)
            .child(
                self.label(label, 13., 520.)
                    .color(if on { self.accent } else { self.ink }),
            )
            .on_press(action)
    }
}

fn starfield(w: f32, h: f32, p: Paint) -> El {
    const STARS: &[(f32, f32, f32, f32)] = &[
        (0.04, 0.12, 2.0, 0.70),
        (0.10, 0.34, 1.4, 0.42),
        (0.18, 0.08, 1.6, 0.55),
        (0.25, 0.46, 1.2, 0.42),
        (0.33, 0.18, 1.4, 0.55),
        (0.42, 0.08, 1.8, 0.55),
        (0.51, 0.29, 1.2, 0.40),
        (0.61, 0.13, 1.6, 0.60),
        (0.71, 0.39, 1.4, 0.45),
        (0.81, 0.10, 1.8, 0.58),
        (0.91, 0.31, 1.3, 0.50),
        (0.97, 0.66, 1.7, 0.42),
        (0.07, 0.78, 1.5, 0.48),
        (0.28, 0.88, 1.3, 0.45),
        (0.48, 0.72, 1.7, 0.54),
        (0.76, 0.84, 1.2, 0.44),
    ];
    let mut field = el().key("starfield").absolute(0., 0.).size(w, h);
    if !p.dark {
        return field;
    }
    field = field
        .child(
            el().absolute(-w * 0.10, h * 0.74)
                .size(w * 0.42, h * 0.36)
                .radius(w * 0.22)
                .fill(p.accent.alpha(0.045)),
        )
        .child(
            el().absolute(w * 0.72, -h * 0.12)
                .size(w * 0.30, h * 0.28)
                .radius(w * 0.16)
                .fill(p.horizon.alpha(0.12)),
        );
    for (x, y, size, opacity) in STARS {
        field = field.child(
            el().absolute(w * x, h * y)
                .size(*size, *size)
                .radius(*size)
                .fill(p.ink.alpha(*opacity * 0.55)),
        );
    }
    field
}

fn gallery_search_button(p: Paint) -> El {
    row()
        .key("search")
        .role("button")
        .label(p.lang.t(
            "搜索 Markdown 文件或命令",
            "Search Markdown files or commands",
        ))
        .focusable(true)
        .h(32.)
        .w(236.)
        .px(11.)
        .gap(8.)
        .center_y()
        .radius(17.)
        .fill(p.bg.alpha(0.46))
        .border(1., p.line)
        .hover(p.hover)
        .child(icon(&SEARCH, 15.).color(p.muted))
        .child(
            p.label(
                p.lang.t("搜索文件或命令", "Search files or commands"),
                12.,
                470.,
            )
            .color(p.muted)
            .grow(1.)
            .shrink()
            .min_w(0.),
        )
        .child(p.label("Ctrl K", 11., 520.).color(p.muted))
        .on_press(State::search)
}

#[allow(
    clippy::too_many_lines,
    reason = "Keep the declarative toolbar layout together."
)]
fn toolbar(s: &State, p: Paint, show: bool) -> El {
    let l = p.lang;
    let mut bar = row()
        .key("toolbar")
        .w_full()
        .h(titlebar::HEIGHT)
        .center_y()
        .gap(2.)
        .pl(10.)
        .pr(titlebar::RIGHT_INSET)
        .fill(p.bg)
        .window_drag();
    if !show {
        bar = bar.pl(titlebar::LEFT_INSET + 4.);
        bar = bar.child(p.tool(
            "sidebar-toggle",
            l.t("显示侧栏", "Show sidebar"),
            &PANEL,
            |s, _| {
                s.prefs.writing.focus_mode = false;
                s.sidebar = true;
            },
        ));
        bar = bar.child(icon(&APP_MARK, 21.).color(p.accent));
    }
    let dir = s.current();
    if let Some(i) = s.active {
        bar = bar.child(tabs::strip(s, p, i));
        if s.tabs[i].pdf.is_some() {
            return bar
                .child(
                    p.label(l.t("PDF · 只读", "PDF · Read-only"), 12., 540.)
                        .color(p.muted)
                        .mr(8.),
                )
                .child(p.tool(
                    "more",
                    l.t("更多操作", "More actions"),
                    &MORE,
                    |s, tx| {
                        s.prompt(Dialog::Options, tx);
                    },
                ));
        }
        for (mode, key, title) in [
            (Mode::Live, "编辑", l.t("编辑", "Edit")),
            (Mode::Source, "源码", l.t("源码", "Source")),
            (Mode::Read, "预览", l.t("预览", "Preview")),
        ] {
            bar = bar.child(p.button(key, title, s.tabs[i].mode == mode, move |s, tx| {
                s.mode(mode, tx);
            }));
        }
        bar = bar.child(p.tool(
            "save",
            l.t("保存  Ctrl+S", "Save  Ctrl+S"),
            &SAVE,
            |s, _| {
                if let Some(i) = s.active {
                    s.save(i, false);
                }
            },
        ));
    } else if let Some(dir) = dir {
        bar = bar
            .child(
                p.label(dir.name(), 15., 510.)
                    .key("folder-title")
                    .shrink()
                    .min_w(0.),
            )
            .child(spacer().key("bar-space"))
            .child(p.tool("add", l.t("新建", "New"), &PLUS, |s, tx| {
                s.prompt(Dialog::Add, tx);
            }))
            .child(p.tool(
                "view",
                l.t("卡片 / 列表", "Grid / List"),
                if s.prefs.list { &LIST } else { &GRID },
                |s, _| {
                    s.prefs.list = !s.prefs.list;
                    s.persist();
                },
            ));
    } else {
        bar = bar
            .child(
                p.label("Easy MD", 15., 510.)
                    .key("folder-title")
                    .shrink()
                    .min_w(0.),
            )
            .child(spacer().key("bar-space"));
    }
    if s.active.is_none() && dir.is_some() {
        bar = bar.child(gallery_search_button(p));
    }
    if s.active.is_some() {
        bar = bar.child(p.tool(
            "search",
            l.t("搜索  Ctrl+F", "Find  Ctrl+F"),
            &SEARCH,
            State::search,
        ));
    }
    bar.child(p.tool(
        "more",
        l.t("更多操作", "More actions"),
        &MORE,
        |s, tx| {
            s.prompt(Dialog::Options, tx);
        },
    ))
}

#[allow(
    clippy::too_many_lines,
    reason = "Keep the root window shell layout together."
)]
pub(super) fn window(s: &State, cx: &mut Cx<State>) -> El {
    let (w, h) = cx.window_size();
    let p = Paint::new(s, cx.system_dark());
    let sidebar = s.sidebar
        && !(s.active.is_some() && s.active_pdf().is_none() && s.prefs.writing.focus_mode);
    let overlay = w < 760. && sidebar;
    // Keep the file tree generous on narrow windows while giving the reading
    // surface more room on desktop widths.
    let side = if w < 960. { 208. } else { 224. };
    let visible = sidebar && !overlay;
    let width = if visible { w - side } else { w };
    let radius = if cx.is_maximized() { 0. } else { 14. };
    let mut root = row()
        .w_full()
        .h_full()
        .fill(p.bg)
        .radius(radius)
        .clip_rounded(radius)
        .border(if cx.is_maximized() { 0. } else { 1. }, p.line)
        .child(starfield(w, h, p))
        .on_drop_files(State::drop_files);
    if visible {
        root = root.child(library::sidebar(s, p, side, h));
    }
    let mut main = col()
        .key("main")
        .w(width)
        .h_full()
        .min_w(0.)
        .child(toolbar(s, p, visible));
    main = main.child(
        if let Some((pdf, path)) = s
            .active
            .and_then(|i| s.tabs[i].pdf.as_ref().map(|pdf| (pdf, &s.tabs[i].path)))
        {
            preview::viewer(pdf, path, p, width, (h - titlebar::HEIGHT).max(220.))
        } else if let Some(i) = s.active {
            // The editor sits below the 44px toolbar. Pass its actual available
            // height so the page frame and pinned outline share the same bottom.
            writing::editor(s, p, i, width, (h - titlebar::HEIGHT).max(220.))
        } else {
            library::gallery(s, p, width)
        },
    );
    root = root.child(main);
    if overlay {
        root = root
            .child(
                el().key("sidebar-backdrop")
                    .absolute(0., 0.)
                    .size(w, h)
                    .fill(Color::BLACK.alpha(0.19))
                    .on_press(|s: &mut State| s.sidebar = false),
            )
            .child(
                library::sidebar(s, p, side, h)
                    .key("sidebar-overlay")
                    .absolute(0., 0.),
            );
    }
    if s.searching {
        if s.active.is_some() {
            let search_width = 480_f32.min(w - 32.).max(320.);
            root = root.child(
                panels::search(s, p)
                    .absolute((w - search_width - 18.).max(16.), titlebar::HEIGHT + 10.)
                    .w(search_width),
            );
        } else {
            let search_width = 440_f32.min(w - 32.).max(280.);
            root = root.child(
                panels::workspace_search(s, p)
                    .absolute((w - search_width - 18.).max(16.), titlebar::HEIGHT + 10.)
                    .w(search_width),
            );
        }
    }
    if let Some(d) = &s.dialog {
        root = root.child(panels::dialog(s, d, p, w, h));
    }
    if !s.message.is_empty() {
        root = root.child(
            row()
                .key("toast")
                .absolute((w - 450.).max(8.), (h - 72.).max(0.))
                .w(434_f32.min(w - 16.))
                .center_y()
                .radius(12.)
                .padding(8.)
                .fill(p.paper)
                .border(1., p.line)
                .shadow(3., 15., p.line)
                .child(
                    p.label(&s.message, 13., 500.)
                        .grow(1.)
                        .shrink()
                        .wrap()
                        .max_lines(3),
                )
                .child(p.tool(
                    "dismiss",
                    p.lang.t("知道了", "Dismiss"),
                    &CLOSE,
                    |s, _| s.message.clear(),
                )),
        );
    }
    // Keep one set of window controls above the sidebar, including its compact overlay.
    root.child(titlebar::controls(cx.is_maximized(), p, w))
}
