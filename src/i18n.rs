//! Interface language: explicit `--lang zh|en` wins wherever it
//! appears; otherwise follow the locale (`LC_ALL > LC_MESSAGES >
//! LANG`, first non-empty value containing `zh`, case-insensitive,
//! means Chinese). JSON field names always stay English.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Zh,
}

impl Lang {
    pub fn code(self) -> &'static str {
        if self.is_zh() {
            "zh"
        } else {
            "en"
        }
    }

    pub fn is_zh(self) -> bool {
        self == Lang::Zh
    }

    /// Pick the string for this language.
    pub fn pick<'a>(self, en: &'a str, zh: &'a str) -> &'a str {
        if self.is_zh() {
            zh
        } else {
            en
        }
    }

    pub fn parse(value: &str) -> Option<Lang> {
        match value.to_ascii_lowercase().as_str() {
            "en" | "en-us" | "english" => Some(Lang::En),
            "zh" | "zh-cn" | "zh-tw" | "zh-hk" | "chinese" => Some(Lang::Zh),
            _ => None,
        }
    }

    /// Locale rule, pure for tests: first non-empty of
    /// LC_ALL / LC_MESSAGES / LANG decides; containing `zh`
    /// (any case) means Chinese, anything else English.
    pub fn from_locale(
        lc_all: Option<&str>,
        lc_messages: Option<&str>,
        lang: Option<&str>,
    ) -> Lang {
        for value in [lc_all, lc_messages, lang].into_iter().flatten() {
            let value = value.trim();
            if !value.is_empty() {
                return if value.to_ascii_lowercase().contains("zh") {
                    Lang::Zh
                } else {
                    Lang::En
                };
            }
        }
        Lang::En
    }

    pub fn detect() -> Lang {
        Lang::from_locale(
            std::env::var("LC_ALL").ok().as_deref(),
            std::env::var("LC_MESSAGES").ok().as_deref(),
            std::env::var("LANG").ok().as_deref(),
        )
    }

    /// Scan raw args for an explicit `--lang` anywhere (before a
    /// `--` separator), so `--help`/errors honor it too. The last
    /// valid occurrence wins, matching the option parser. Invalid
    /// values are left for the parser to report.
    pub fn scan_args(args: &[String]) -> Option<Lang> {
        let mut found = None;
        let mut i = 0;
        while i < args.len() {
            let arg = &args[i];
            if arg == "--" {
                break;
            }
            if arg == "--lang" {
                if let Some(value) = args.get(i + 1) {
                    if let Some(lang) = Lang::parse(value) {
                        found = Some(lang);
                    }
                    i += 1;
                }
            } else if let Some(value) = arg.strip_prefix("--lang=") {
                if let Some(lang) = Lang::parse(value) {
                    found = Some(lang);
                }
            }
            i += 1;
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_priority_and_zh_detection() {
        assert_eq!(Lang::from_locale(Some("zh_CN.UTF-8"), None, None), Lang::Zh);
        assert_eq!(
            Lang::from_locale(Some("en_US.UTF-8"), None, Some("zh_CN.UTF-8")),
            Lang::En,
            "LC_ALL beats LANG"
        );
        assert_eq!(
            Lang::from_locale(Some(""), Some("zh_TW.UTF-8"), Some("en_US.UTF-8")),
            Lang::Zh,
            "empty LC_ALL falls through to LC_MESSAGES"
        );
        assert_eq!(
            Lang::from_locale(None, Some("C"), Some("zh_CN.UTF-8")),
            Lang::En,
            "LC_MESSAGES beats LANG"
        );
        assert_eq!(Lang::from_locale(None, None, Some("ZH_hans")), Lang::Zh);
        assert_eq!(Lang::from_locale(None, None, None), Lang::En);
        assert_eq!(Lang::from_locale(Some("  "), None, Some("zh")), Lang::Zh);
    }

    #[test]
    fn scan_args_any_position() {
        let args: Vec<String> = ["probe", "git", "--lang", "zh", "--help"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(Lang::scan_args(&args), Some(Lang::Zh));
        let args: Vec<String> = ["--lang=en", "--help"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(Lang::scan_args(&args), Some(Lang::En));
        let args: Vec<String> = ["probe", "--", "--lang", "zh"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(Lang::scan_args(&args), None, "after -- is a target");
        let args: Vec<String> = ["--lang", "fr"].iter().map(|s| s.to_string()).collect();
        assert_eq!(Lang::scan_args(&args), None);
    }
}
