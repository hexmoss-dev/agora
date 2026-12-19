pub use meridian_i18n;

pub static CATALOG: meridian_i18n::Catalog =
    meridian_i18n::Catalog::new("agora", include_str!("../locale/en-US/agora.ftl"));

#[macro_export]
macro_rules! tr {
    ($($message:tt)+) => {
        $crate::i18n::meridian_i18n::tr!(@ $crate::i18n::CATALOG, $($message)+)
    };
}

pub fn active_locale() -> Option<String> {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(raw) = std::env::var(var) {
            let trimmed = raw.trim();
            if !trimmed.is_empty() && trimmed != "C" && trimmed != "POSIX" {
                let base = trimmed.split('.').next().unwrap_or(trimmed);
                return Some(base.to_owned());
            }
        }
    }
    None
}
