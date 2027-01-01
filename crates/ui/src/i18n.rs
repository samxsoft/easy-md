use std::sync::OnceLock;

/// Active UI language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Zh,
    En,
}

impl Lang {
    /// Resolve the persisted language preference:
    /// `0` = follow system, `1` = Simplified Chinese, `2` = English.
    pub fn from_pref(pref: u8) -> Self {
        match pref {
            1 => Self::Zh,
            2 => Self::En,
            _ => system_lang(),
        }
    }

    pub const fn is_en(self) -> bool {
        matches!(self, Self::En)
    }

    /// Pick between Simplified Chinese and English static strings with zero allocation.
    pub const fn t(self, zh: &'static str, en: &'static str) -> &'static str {
        match self {
            Self::Zh => zh,
            Self::En => en,
        }
    }

    /// Localized display name for a built-in document theme (`0` = Follow UI).
    pub fn doc_theme_label(self, preset: u8) -> &'static str {
        if self.is_en() {
            easy_md_theme::DocTheme::label_en(preset)
        } else {
            easy_md_theme::DocTheme::label(preset)
        }
    }
}

/// Detect the OS UI language once and cache it.
pub fn system_lang() -> Lang {
    static DETECTED: OnceLock<Lang> = OnceLock::new();
    *DETECTED.get_or_init(detect_system_lang)
}

fn detect_system_lang() -> Lang {
    for key in ["EASY_MD_LANG", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(key) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                let lower = trimmed.to_ascii_lowercase();
                if lower.starts_with("zh") {
                    return Lang::Zh;
                }
                if lower.starts_with("en") || lower == "c" || lower == "posix" {
                    return Lang::En;
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        // SAFETY: `GetUserDefaultUILanguage` takes no arguments and returns the user's Win32 LANGID.
        let lang_id = unsafe { GetUserDefaultUILanguage() };
        // Primary language ID 0x0004 is LANG_CHINESE.
        if (lang_id & 0x03ff) == 0x0004 {
            return Lang::Zh;
        }
        Lang::En
    }

    #[cfg(not(target_os = "windows"))]
    {
        Lang::En
    }
}
