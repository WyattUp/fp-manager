//! 应用界面语言（简体中文 / English）及后端提示文案。

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Zh,
    En,
}

impl Lang {
    pub fn parse(s: &str) -> Self {
        let lower = s.trim().to_ascii_lowercase();
        if lower == "en" || lower.starts_with("en-") || lower.starts_with("en_") {
            Self::En
        } else {
            Self::Zh
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Zh => "zh-CN",
            Self::En => "en-US",
        }
    }

    pub fn is_en(self) -> bool {
        matches!(self, Self::En)
    }

    pub fn app_title(self) -> &'static str {
        match self {
            Self::Zh => "指纹环境管理",
            Self::En => "FP Manager",
        }
    }

    pub fn tray_empty(self) -> &'static str {
        match self {
            Self::Zh => "还没有环境",
            Self::En => "No profiles yet",
        }
    }

    pub fn tray_show(self) -> &'static str {
        match self {
            Self::Zh => "打开主窗口",
            Self::En => "Show Window",
        }
    }

    pub fn tray_quit(self) -> &'static str {
        match self {
            Self::Zh => "退出",
            Self::En => "Quit",
        }
    }

    pub fn default_new_name(self) -> &'static str {
        match self {
            Self::Zh => "新环境",
            Self::En => "New Profile",
        }
    }

    pub fn clone_name(self, src: &str) -> String {
        match self {
            Self::Zh => format!("{src} 副本"),
            Self::En => format!("{src} Copy"),
        }
    }

    pub fn shortcut_desc(self, name: &str) -> String {
        match self {
            Self::Zh => format!("用指纹环境管理启动「{name}」"),
            Self::En => format!("Launch \"{name}\" with FP Manager"),
        }
    }

    pub fn preview_no_kernel(self) -> &'static str {
        match self {
            Self::Zh => "<未设置内核>",
            Self::En => "<kernel not set>",
        }
    }

    pub fn pick(self, zh: &'static str, en: &'static str) -> &'static str {
        match self {
            Self::Zh => zh,
            Self::En => en,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_language_codes_cleanly() {
        assert_eq!(Lang::parse("en"), Lang::En);
        assert_eq!(Lang::parse("en-US"), Lang::En);
        assert_eq!(Lang::parse("EN_GB"), Lang::En);
        assert_eq!(Lang::parse("zh-CN"), Lang::Zh);
        assert_eq!(Lang::parse(""), Lang::Zh);
    }
}
