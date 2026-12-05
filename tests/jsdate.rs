use homeassistant_mcp::jsdate::parse;

#[test]
fn iso_forms_with_an_offset_or_date_only_are_utc() {
    assert_eq!(parse("2026-06-07T10:00:00Z"), Some(1_780_826_400_000));
    assert_eq!(parse("2026-06-07T12:00:00+02:00"), Some(1_780_826_400_000));
    assert_eq!(
        parse("2026-06-07T12:00:00.123456+0200"),
        Some(1_780_826_400_123)
    );
    assert_eq!(parse("2026-06-07"), Some(1_780_790_400_000));
    assert_eq!(parse("2026"), Some(1_767_225_600_000));
    assert_eq!(parse("not-a-date"), None);
    assert_eq!(parse("2026-13-01"), None);
    assert_eq!(parse("1700000000000"), None);
}

#[test]
fn legacy_forms_follow_the_v8_parser() {
    assert_eq!(
        parse("Sun, 07 Jun 2026 10:00:00 GMT"),
        Some(1_780_826_400_000)
    );
    assert_eq!(parse("2026-06-07 10:00:00Z"), Some(1_780_826_400_000));
    assert_eq!(parse("10UTC-1492326:00"), Some(2_079_300_704_000));
}

#[cfg(unix)]
#[test]
fn offsetless_date_times_are_local_time() {
    std::env::set_var("TZ", "Europe/Zurich");
    assert_eq!(parse("2026-06-07T10:00:00"), Some(1_780_819_200_000));
    assert_eq!(parse("2026-01-15T12:00:00"), Some(1_768_474_800_000));
    assert_eq!(parse("2026-06-07 10:00"), Some(1_780_819_200_000));
    assert_eq!(parse("2026-06-07"), Some(1_780_790_400_000));
    assert_eq!(parse("2026-03-29T02:30:00"), Some(1_774_747_800_000));
    assert_eq!(parse("2026-10-25T02:30:00"), Some(1_792_888_200_000));
}
