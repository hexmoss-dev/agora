use super::*;

#[test]
fn formats_byte_sizes_across_units() {
    assert_eq!(format_bytes(512), tr!("size-bytes", count = 512));
    assert_eq!(format_bytes(1), tr!("size-bytes", count = 1));
    assert_eq!(format_bytes(1536), tr!("size-kb", value = "1.5"));
    assert_eq!(format_bytes(5 * 1024 * 1024), tr!("size-mb", value = "5.0"));
    assert_eq!(
        format_bytes(2 * 1024 * 1024 * 1024),
        tr!("size-gb", value = "2.0")
    );
}

#[test]
fn formats_updates_tab_label_with_cap() {
    assert_eq!(updates_tab_label(0), tr!("tab-updates"));
    assert_eq!(updates_tab_label(4), tr!("tab-updates-count", count = 4));
    assert_eq!(updates_tab_label(120), tr!("tab-updates-overflow"));
}

#[test]
fn formats_version_transitions() {
    assert_eq!(format_version_change(Some("1.0"), "1.2"), "1.0 → 1.2");
    assert_eq!(format_version_change(Some("1.2"), "1.2"), "1.2");
    assert_eq!(format_version_change(None, "2.0"), "2.0");
}

#[test]
fn formats_epoch_timestamp_for_12h_and_24h_clocks() {
    let first_12h = format_epoch_timestamp(1_765_900_000, false).expect("valid timestamp");
    let second_12h =
        format_epoch_timestamp(1_765_900_000 + 12 * 3600, false).expect("valid timestamp");
    let first_24h = format_epoch_timestamp(1_765_900_000, true).expect("valid timestamp");
    let second_24h =
        format_epoch_timestamp(1_765_900_000 + 12 * 3600, true).expect("valid timestamp");
    assert!(
        first_12h != first_24h || second_12h != second_24h,
        "expected 12h and 24h outputs to differ: 12h=({first_12h:?}, {second_12h:?}) 24h=({first_24h:?}, {second_24h:?})"
    );
    assert!(!first_24h.contains("AM") && !first_24h.contains("PM"));
}
