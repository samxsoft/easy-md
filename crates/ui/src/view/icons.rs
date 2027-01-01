//! Monoline toolbar glyphs, 24 point grid.
use rune::Icon;
macro_rules! glyph {
    ($name:ident,$d:literal)=>{pub static $name:Icon=Icon{name:stringify!($name),view:24.,body:concat!("<path stroke=\"currentColor\" fill=\"none\" stroke-width=\"1.85\" stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"",$d,"\"/>")};}
}
pub static APP_MARK: Icon = Icon {
    name: "app-mark",
    view: 24.,
    body: r##"<rect x="2" y="2" width="20" height="20" rx="5.5" fill="currentColor" opacity=".16"/><path d="M6.5 4.5h7.2l3.8 3.8v11.2h-11z" fill="currentColor" opacity=".95"/><path d="M13.7 4.5v3.8h3.8" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" opacity=".55"/><path d="M8.4 15.2v-4.2l2.1 2.4 2.1-2.4v4.2M15.4 11v4m-1.4-1.3 1.4 1.5 1.4-1.5" fill="none" stroke="#ffffff" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round"/>"##,
};
glyph!(
    FOLDER,
    "M2 8V5Q2 3 4 3H9L12 6H20Q22 6 22 8V18Q22 20 20 20H4Q2 20 2 18ZM2 9H22"
);
glyph!(
    OPEN_FOLDER,
    "M2 8V5Q2 3 4 3H9L11.5 6H19Q21 6 21 8V10M2 10H22L19.5 18.5Q19 20 17.5 20H4.5Q3 20 2.5 18.5Z"
);
pub static MD_FILE: Icon = Icon {
    name: "md-file",
    view: 24.,
    body: r#"<path d="M5 3.8Q5 2.2 6.6 2.2H14.2L19.5 7.5V20.2Q19.5 21.8 17.9 21.8H6.6Q5 21.8 5 20.2Z" fill="currentColor" opacity=".13" stroke="currentColor" stroke-width="1.75" stroke-linejoin="round"/><path d="M14.2 2.2V7.5H19.5" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linejoin="round"/><path d="M7.6 17.2V11.8L10 14.5L12.4 11.8V17.2M15.6 11.8V17M14.1 15.5L15.6 17.1L17.1 15.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
pub static PDF_FILE: Icon = Icon {
    name: "pdf-file",
    view: 24.,
    body: r##"<path d="M5 3.8Q5 2.2 6.6 2.2H14.2L19.5 7.5V20.2Q19.5 21.8 17.9 21.8H6.6Q5 21.8 5 20.2Z" fill="currentColor" opacity=".14" stroke="currentColor" stroke-width="1.75" stroke-linejoin="round"/><path d="M14.2 2.2V7.5H19.5" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linejoin="round"/><rect x="7.4" y="11.2" width="9.2" height="6.2" rx="1.6" fill="currentColor"/><path d="M9.4 15.9V12.7H11.1Q12.1 12.7 12.1 13.7Q12.1 14.7 11.1 14.7H9.4M13.6 12.7H15.2M13.6 14.3H14.8M13.6 15.9V12.7" fill="none" stroke="#ffffff" stroke-width="1.15" stroke-linecap="round" stroke-linejoin="round"/>"##,
};
glyph!(RIGHT, "M9 6L15 12L9 18");
glyph!(LEFT, "M15 6L9 12L15 18");
glyph!(DOWN, "M5 9L12 16L19 9");
glyph!(UP, "M5 15L12 8L19 15");
glyph!(PLUS, "M4 12H20M12 4V20");
glyph!(
    PANEL,
    "M2 6Q2 4 4 4H20Q22 4 22 6V18Q22 20 20 20H4Q2 20 2 18ZM8 4V20"
);
glyph!(
    SEARCH,
    "M18 10.5A7.5 7.5 0 1 0 3 10.5A7.5 7.5 0 0 0 18 10.5M16 16L22 22"
);
glyph!(
    MORE,
    "M4 12a.8 .8 0 1 0 1.6 0a.8 .8 0 1 0 -1.6 0M11.2 12a.8 .8 0 1 0 1.6 0a.8 .8 0 1 0 -1.6 0M18.4 12a.8 .8 0 1 0 1.6 0a.8 .8 0 1 0 -1.6 0"
);
glyph!(
    GRID,
    "M4 4H10V10H4ZM14 4H20V10H14ZM4 14H10V20H4ZM14 14H20V20H14Z"
);
glyph!(LIST, "M3 5H4M3 12H4M3 19H4M8 5H21M8 12H21M8 19H21");
glyph!(CLOSE, "M6 6L18 18M18 6L6 18");
glyph!(PIN, "M8 3H16M9 3V9L5 13V15H19V13L15 9V3M12 15V22");
glyph!(MINIMIZE, "M5 12H19");
#[cfg(target_os = "macos")]
glyph!(MAXIMIZE, "M5 12V5H12M12 19H19V12M5 5L19 19");
#[cfg(target_os = "macos")]
glyph!(RESTORE, "M5 12H12V5M12 19V12H19M5 5L19 19");
#[cfg(not(target_os = "macos"))]
glyph!(WIN_MAXIMIZE, "M5 5H19V19H5Z");
#[cfg(not(target_os = "macos"))]
glyph!(WIN_RESTORE, "M5 8H16V19H5ZM8 8V5H19V16H16");
glyph!(SAVE, "M4 3H17L21 7V21H3V3ZM8 3V10H16V3M8 21V14H16V21");
glyph!(FONT_SMALLER, "M3 18L8 6L13 18M5 14H11M15 12H21");
glyph!(FONT_LARGER, "M3 18L8 6L13 18M5 14H11M18 9V15M15 12H21");
glyph!(
    SETTINGS,
    "M15.5 12A3.5 3.5 0 1 1 8.5 12A3.5 3.5 0 1 1 15.5 12ZM10 2H14L15 5L17 6L20 5L22 9L20 11V13L22 15L20 19L17 18L15 19L14 22H10L9 19L7 18L4 19L2 15L4 13V11L2 9L4 5L7 6L9 5Z"
);
