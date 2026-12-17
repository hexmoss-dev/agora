pub use meridian_i18n;

pub static CATALOG: meridian_i18n::Catalog =
    meridian_i18n::Catalog::new("agora", include_str!("../locale/en-US/agora.ftl"));

#[macro_export]
macro_rules! tr {
    ($($message:tt)+) => {
        $crate::i18n::meridian_i18n::tr!(@ $crate::i18n::CATALOG, $($message)+)
    };
}
