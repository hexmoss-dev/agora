use meridian_time::{Clock, TimeZone, Written};

use crate::tr;

pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

    if bytes < 1024 {
        return tr!("size-bytes", count = bytes);
    }
    let value = bytes as f64;
    if value < MIB {
        tr!("size-kb", value = format_decimal(value / KIB))
    } else if value < GIB {
        tr!("size-mb", value = format_decimal(value / MIB))
    } else {
        tr!("size-gb", value = format_decimal(value / GIB))
    }
}

pub fn updates_tab_label(count: usize) -> String {
    if count == 0 {
        tr!("tab-updates")
    } else if count > 99 {
        tr!("tab-updates-overflow")
    } else {
        tr!("tab-updates-count", count = count as u64)
    }
}

pub fn format_epoch_timestamp(epoch_secs: i64) -> Option<String> {
    let instant = jiff::Timestamp::from_second(epoch_secs).ok()?;
    let zoned = meridian_time::ZonedDateTime::new(instant, TimeZone::system());
    Some(meridian_time::date_time(
        zoned.datetime(),
        Written::ShortDayMonth,
        Clock::TwentyFourHour,
    ))
}

pub fn format_version_change(old: Option<&str>, new: &str) -> String {
    match old {
        Some(previous) if !previous.is_empty() && previous != new => {
            format!("{previous} → {new}")
        }
        _ => new.to_owned(),
    }
}

fn format_decimal(value: f64) -> String {
    if value >= 100.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_byte_sizes_across_units() {
        assert_eq!(format_bytes(512), "512 bytes");
        assert_eq!(format_bytes(1), "1 byte");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.0 GB");
    }

    #[test]
    fn formats_updates_tab_label_with_cap() {
        assert_eq!(updates_tab_label(0), "Updates");
        assert_eq!(updates_tab_label(4), "Updates (4)");
        assert_eq!(updates_tab_label(120), "Updates (99+)");
    }

    #[test]
    fn formats_version_transitions() {
        assert_eq!(format_version_change(Some("1.0"), "1.2"), "1.0 → 1.2");
        assert_eq!(format_version_change(Some("1.2"), "1.2"), "1.2");
        assert_eq!(format_version_change(None, "2.0"), "2.0");
    }
}
