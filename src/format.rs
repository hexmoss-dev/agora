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

pub fn format_epoch_timestamp(epoch_secs: i64, clock_24h: bool) -> Option<String> {
    let instant = jiff::Timestamp::from_second(epoch_secs).ok()?;
    let zoned = meridian_time::ZonedDateTime::new(instant, TimeZone::system());
    let clock = if clock_24h {
        Clock::TwentyFourHour
    } else {
        Clock::TwelveHour
    };
    Some(meridian_time::date_time(
        zoned.datetime(),
        Written::ShortDayMonth,
        clock,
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
mod tests;
