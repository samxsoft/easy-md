//! 主题 schema 与设计令牌。

/// 一组与组件无关的颜色令牌。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorTokens {
    /// 窗口底色。
    pub void: String,
    /// 面板底色。
    pub deep: String,
    /// 主文字颜色。
    pub ink: String,
    /// 主强调色。
    pub accent: String,
    /// 毛玻璃面板的基础填充。
    pub glass_background: String,
    /// 毛玻璃面板的不透明度，使用百分比表示。
    pub glass_opacity_percent: u8,
    /// 毛玻璃背景模糊半径，单位由 UI 适配层解释。
    pub glass_blur: u16,
}

/// Theme mode selected by the user or inherited from the operating system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    /// Follow the operating system.
    System,
    /// Use the light palette.
    Light,
    /// Use the dark palette.
    Dark,
}

/// A reusable Apple-style translucent surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialTokens {
    /// Base fill color.
    pub background: String,
    /// Fill opacity in percent.
    pub opacity_percent: u8,
    /// Background blur radius.
    pub blur: u16,
    /// Hairline border color.
    pub border: String,
    /// Top-edge highlight color.
    pub highlight: String,
    /// Shadow color.
    pub shadow: String,
    /// Corner radius.
    pub radius: u16,
}

/// Complete theme state consumed by the UI adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    /// Active mode.
    pub mode: ThemeMode,
    /// Semantic color tokens.
    pub colors: ColorTokens,
    /// Window material.
    pub window: MaterialTokens,
    /// Sidebar material.
    pub sidebar: MaterialTokens,
    /// Editor material.
    pub editor: MaterialTokens,
    /// Floating controls material.
    pub floating: MaterialTokens,
}

/// 内置的深色基础主题。
#[must_use]
pub fn default_dark() -> ColorTokens {
    ColorTokens {
        void: "#0b1020".into(),
        deep: "#121a2b".into(),
        ink: "#edf3ff".into(),
        accent: "#ff7a66".into(),
        glass_background: "#ffffff".into(),
        glass_opacity_percent: 72,
        glass_blur: 24,
    }
}

/// Returns the built-in dark Apple-style theme.
#[must_use]
pub fn dark_theme() -> Theme {
    let colors = default_dark();
    Theme {
        mode: ThemeMode::Dark,
        window: material(
            &colors.deep,
            76,
            colors.glass_blur,
            "#ffffff26",
            "#ffffff12",
            "#00000052",
            18,
        ),
        sidebar: material(
            &colors.deep,
            66,
            28,
            "#ffffff24",
            "#ffffff18",
            "#00000040",
            16,
        ),
        editor: material("#0f1728", 78, 22, "#ffffff18", "#ffffff0d", "#00000030", 14),
        floating: material(
            &colors.deep,
            86,
            32,
            "#ffffff34",
            "#ffffff22",
            "#00000066",
            14,
        ),
        colors,
    }
}

/// Returns a light counterpart with the same semantic structure.
#[must_use]
pub fn light_theme() -> Theme {
    let colors = ColorTokens {
        void: "#eef2f7".into(),
        deep: "#f8fafc".into(),
        ink: "#172033".into(),
        accent: "#007aff".into(),
        glass_background: "#ffffff".into(),
        glass_opacity_percent: 72,
        glass_blur: 24,
    };
    Theme {
        mode: ThemeMode::Light,
        window: material(
            &colors.void,
            68,
            26,
            "#ffffffb8",
            "#ffffffcc",
            "#18304d26",
            18,
        ),
        sidebar: material(
            &colors.glass_background,
            64,
            30,
            "#ffffffa8",
            "#ffffffcc",
            "#18304d1f",
            16,
        ),
        editor: material(
            &colors.glass_background,
            76,
            22,
            "#ffffffcc",
            "#ffffffdd",
            "#18304d18",
            14,
        ),
        floating: material(
            &colors.glass_background,
            88,
            34,
            "#ffffffd6",
            "#ffffffee",
            "#18304d33",
            14,
        ),
        colors,
    }
}

fn material(
    background: &str,
    opacity_percent: u8,
    blur: u16,
    border: &str,
    highlight: &str,
    shadow: &str,
    radius: u16,
) -> MaterialTokens {
    MaterialTokens {
        background: background.into(),
        opacity_percent,
        blur,
        border: border.into(),
        highlight: highlight.into(),
        shadow: shadow.into(),
        radius,
    }
}

#[cfg(test)]
mod tests {
    use super::{ThemeMode, dark_theme, default_dark};

    #[test]
    fn default_theme_has_primary_tokens() {
        let theme = default_dark();
        assert_ne!(theme.void, "");
        assert_ne!(theme.accent, "");
    }

    #[test]
    fn dark_theme_exposes_glass_materials() {
        let theme = dark_theme();
        assert_eq!(theme.mode, ThemeMode::Dark);
        assert!(theme.window.blur > 0);
        assert!(theme.sidebar.opacity_percent < 100);
    }
}

/// A complete visual and typographic theme for Markdown documents and exports.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DocTheme {
    /// Stable preset index persisted in `settings.json` (`1..=6`).
    pub id: u8,
    /// Display name shown in the UI (Chinese).
    pub name: &'static str,
    /// Display name shown in the UI (English).
    pub name_en: &'static str,
    /// Whether this document surface is dark.
    pub dark: bool,
    /// Document page background color (`#RRGGBB`).
    pub page: &'static str,
    /// Primary body text color (`#RRGGBB`).
    pub body: &'static str,
    /// Heading text color (`#RRGGBB`).
    pub heading: &'static str,
    /// Muted / blockquote text color (`#RRGGBB`).
    pub muted: &'static str,
    /// Accent / link color (`#RRGGBB`).
    pub accent: &'static str,
    /// Inline code and fenced code block background (`#RRGGBB`).
    pub code_bg: &'static str,
    /// Hairline border color for tables, rules, and code blocks (`#RRGGBB`).
    pub border: &'static str,
    /// Base reading font size in logical pixels.
    pub font_size: f32,
    /// Line-height multiplier relative to `font_size`.
    pub line_height: f32,
    /// Preferred maximum reading column width in logical pixels.
    pub max_width: f32,
    /// CSS font-family stack used for HTML and PDF export.
    pub font_family: &'static str,
}

/// Label for the automatic document theme option that follows the UI theme (Chinese).
pub const DOC_THEME_FOLLOW_LABEL: &str = "随界面";

/// Label for the automatic document theme option that follows the UI theme (English).
pub const DOC_THEME_FOLLOW_LABEL_EN: &str = "Follow UI";

/// Built-in Markdown document themes (indices `1..=6` in `settings.json`).
pub const DOC_THEMES: &[DocTheme] = &[
    DocTheme {
        id: 1,
        name: "白纸",
        name_en: "Paper",
        dark: false,
        page: "#fbfcf8",
        body: "#232529",
        heading: "#111827",
        muted: "#5c6470",
        accent: "#0968cd",
        code_bg: "#f1f4f8",
        border: "#dce2ea",
        font_size: 17.0,
        line_height: 1.64,
        max_width: 860.0,
        font_family: r#"-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif"#,
    },
    DocTheme {
        id: 2,
        name: "暖纸",
        name_en: "Warm",
        dark: false,
        page: "#faf5e9",
        body: "#433626",
        heading: "#2b1e10",
        muted: "#7a6852",
        accent: "#a6531c",
        code_bg: "#f1e8d6",
        border: "#dfd3bc",
        font_size: 17.5,
        line_height: 1.74,
        max_width: 780.0,
        font_family: r#""Georgia", "Songti SC", "Noto Serif CJK SC", "STSong", serif"#,
    },
    DocTheme {
        id: 3,
        name: "夜读",
        name_en: "Night",
        dark: true,
        page: "#0f1726",
        body: "#dce6f5",
        heading: "#f1f5ff",
        muted: "#93a4be",
        accent: "#60a5fa",
        code_bg: "#172238",
        border: "#283752",
        font_size: 17.0,
        line_height: 1.66,
        max_width: 860.0,
        font_family: r#"-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif"#,
    },
    DocTheme {
        id: 4,
        name: "护眼绿",
        name_en: "Sage",
        dark: false,
        page: "#edf5ed",
        body: "#233326",
        heading: "#132618",
        muted: "#556b59",
        accent: "#1e7a4c",
        code_bg: "#dfece0",
        border: "#c4dac6",
        font_size: 17.0,
        line_height: 1.68,
        max_width: 840.0,
        font_family: r#"-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif"#,
    },
    DocTheme {
        id: 5,
        name: "GitHub",
        name_en: "GitHub",
        dark: false,
        page: "#ffffff",
        body: "#1f2328",
        heading: "#1f2328",
        muted: "#59636e",
        accent: "#0969da",
        code_bg: "#f6f8fa",
        border: "#d0d7de",
        font_size: 16.0,
        line_height: 1.60,
        max_width: 920.0,
        font_family: r#"-apple-system, BlinkMacSystemFont, "Segoe UI", "Noto Sans", "PingFang SC", sans-serif"#,
    },
    DocTheme {
        id: 6,
        name: "柔灰暗",
        name_en: "Slate",
        dark: true,
        page: "#1e2026",
        body: "#d8dce4",
        heading: "#eef1f6",
        muted: "#959ca8",
        accent: "#a78bfa",
        code_bg: "#272a32",
        border: "#363b47",
        font_size: 17.0,
        line_height: 1.66,
        max_width: 860.0,
        font_family: r#"-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif"#,
    },
];

impl DocTheme {
    /// Resolve a persisted `paper` preference (`0` = follow UI, `1..=6` = built-in preset).
    #[must_use]
    pub fn resolve(preset: u8, ui_dark: bool) -> Self {
        let target = if preset == 0 {
            if ui_dark { 3 } else { 1 }
        } else {
            preset
        };
        DOC_THEMES
            .iter()
            .copied()
            .find(|theme| theme.id == target)
            .unwrap_or(DOC_THEMES[0])
    }

    /// Return the display name for a persisted `paper` preference (`0` returns `"随界面"`).
    #[must_use]
    pub fn label(preset: u8) -> &'static str {
        if preset == 0 {
            return DOC_THEME_FOLLOW_LABEL;
        }
        DOC_THEMES
            .iter()
            .find(|theme| theme.id == preset)
            .map_or(DOC_THEME_FOLLOW_LABEL, |theme| theme.name)
    }

    /// Return the English display name for a persisted `paper` preference (`0` returns `"Follow UI"`).
    #[must_use]
    pub fn label_en(preset: u8) -> &'static str {
        if preset == 0 {
            return DOC_THEME_FOLLOW_LABEL_EN;
        }
        DOC_THEMES
            .iter()
            .find(|theme| theme.id == preset)
            .map_or(DOC_THEME_FOLLOW_LABEL_EN, |theme| theme.name_en)
    }
}

/// Optional user overrides in theme.json. Omitted fields follow the selected preset.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct Palette {
    /// Sidebar tint.
    pub sidebar: Option<String>,
    /// Interface accent.
    pub accent: Option<String>,
    /// Document background.
    pub page: Option<String>,
    /// Document body text.
    pub text: Option<String>,
    /// Reading font size in logical pixels.
    pub size: Option<u8>,
}

impl Palette {
    /// Load and validate theme colors and size.
    /// # Errors
    /// Returns a diagnostic for malformed JSON, color or font size.
    pub fn load(bytes: &[u8]) -> Result<Self, String> {
        let theme: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        for color in [&theme.sidebar, &theme.accent, &theme.page, &theme.text]
            .into_iter()
            .flatten()
        {
            if color.len() != 7
                || !color.starts_with('#')
                || !color[1..].bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err(format!("无效颜色 {color}，请使用 #RRGGBB"));
            }
        }
        if theme.size.is_some_and(|n| !(12..=36).contains(&n)) {
            return Err("字号范围为 12–36".into());
        }
        Ok(theme)
    }
}
#[test]
fn palette_limits() {
    assert!(Palette::load(br#"{"size":42}"#).is_err());
    assert!(Palette::load(br#"{"page":"oops"}"#).is_err());
    assert_eq!(Palette::load(br#"{"size":19}"#).unwrap().size, Some(19));
}
