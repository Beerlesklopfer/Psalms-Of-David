// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The time rules of an alarm: the expectations of the David server tests (`server/tests/alarm_api.rs`), kept here so the rules
//! can be checked without the server.

use psalm_alarm::{RETRY_MS, dst_warning, next_fire_after, next_fire_at, parse_time};

/// The instant of a wall-clock time in Europe/Berlin (independent of the code under test).
fn berlin(y: i16, mo: i8, d: i8, h: i8, mi: i8) -> i64 {
    jiff::civil::date(y, mo, d).at(h, mi, 0, 0).in_tz("Europe/Berlin").unwrap().timestamp().as_millisecond()
}

fn utc(y: i16, mo: i8, d: i8, h: i8, mi: i8) -> i64 {
    jiff::civil::date(y, mo, d).at(h, mi, 0, 0).in_tz("UTC").unwrap().timestamp().as_millisecond()
}

fn berlin_zone() -> jiff::tz::TimeZone {
    jiff::tz::TimeZone::get("Europe/Berlin").unwrap()
}

/// Local (Berlin) clock reading of an instant, as `(date, hour, minute)`.
fn berlin_clock(ms: i64) -> (String, i8, i8) {
    let z = jiff::Timestamp::from_millisecond(ms).unwrap().to_zoned(berlin_zone());
    (z.date().to_string(), z.hour(), z.minute())
}

/// `n` rings in a row: each one is computed from the previous ring by `next_fire_after`, never by adding a span.
fn rings(start_ms: i64, n: usize, h: i8, m: i8, weekdays: i64) -> Vec<i64> {
    let tz = berlin_zone();
    let mut out = Vec::new();
    let mut at = next_fire_at(start_ms, &tz, h, m, weekdays).unwrap();
    out.push(at);
    for _ in 1..n {
        at = next_fire_after(at, &tz, h, m, weekdays).unwrap();
        out.push(at);
    }
    out
}

// ---- parse_time ----

#[test]
fn parse_time_takes_only_hh_mm() {
    assert_eq!(parse_time("07:05"), Some((7, 5)));
    assert_eq!(parse_time("23:59"), Some((23, 59)));
    assert_eq!(parse_time("00:00"), Some((0, 0)));
}

#[test]
fn invalid_time_is_refused() {
    for bad in ["7:00", "24:00", "07:60", "07-00", "+7:00", "07:0", "07:00 ", "ab:cd", "", "0700", "99:99"] {
        assert_eq!(parse_time(bad), None, "{bad:?} must be refused");
    }
}

// ---- next_fire_at: one-time and weekday masks ----

#[test]
fn next_fire_at_takes_the_listed_weekdays() {
    let tz = berlin_zone();
    // Saturday 2026-12-26 12:00: the next Monday to Friday 07:00 is Monday 2026-12-28.
    assert_eq!(next_fire_at(berlin(2026, 12, 26, 12, 0), &tz, 7, 0, 31), Some(berlin(2026, 12, 28, 7, 0)));
    // Sunday only (bit 6), from Friday 2026-12-25: Sunday 2026-12-27.
    let fri = berlin(2026, 12, 25, 8, 0);
    assert_eq!(next_fire_at(fri, &tz, 7, 0, 64), Some(berlin(2026, 12, 27, 7, 0)));
    // Every day (127) from Friday 08:00: Saturday 07:00.
    assert_eq!(next_fire_at(fri, &tz, 7, 0, 127), Some(berlin(2026, 12, 26, 7, 0)));
}

#[test]
fn one_time_alarm_at_0700_from_0600_is_today_and_from_0800_is_tomorrow() {
    let tz = berlin_zone();
    // Before 07:00: today's 07:00.
    assert_eq!(next_fire_at(berlin(2026, 12, 25, 6, 0), &tz, 7, 0, 0), Some(berlin(2026, 12, 25, 7, 0)));
    // After 07:00: tomorrow's 07:00, no weekday condition.
    assert_eq!(next_fire_at(berlin(2026, 12, 25, 8, 0), &tz, 7, 0, 0), Some(berlin(2026, 12, 26, 7, 0)));
    // A time that is exactly now counts.
    assert_eq!(next_fire_at(berlin(2026, 12, 25, 7, 0), &tz, 7, 0, 0), Some(berlin(2026, 12, 25, 7, 0)));
}

#[test]
fn one_time_alarm_has_no_next_ring_after_it_rang() {
    let tz = berlin_zone();
    assert_eq!(next_fire_after(berlin(2026, 12, 25, 7, 0), &tz, 7, 0, 0), None);
    // A repeating alarm of the same time does have one.
    assert_eq!(next_fire_after(berlin(2026, 12, 25, 7, 0), &tz, 7, 0, 127), Some(berlin(2026, 12, 26, 7, 0)));
}

#[test]
fn next_fire_at_follows_winter_and_summer_time_of_berlin() {
    let tz = berlin_zone();
    // Summer (CEST, UTC+2): 06:30 local is 04:30 UTC.
    let summer = next_fire_at(berlin(2026, 7, 1, 12, 0), &tz, 6, 30, 127).unwrap();
    assert_eq!(summer, berlin(2026, 7, 2, 6, 30));
    assert_eq!(summer, utc(2026, 7, 2, 4, 30));
    // Winter (CET, UTC+1): 06:30 local is 05:30 UTC.
    let winter = next_fire_at(berlin(2026, 12, 25, 12, 0), &tz, 6, 30, 127).unwrap();
    assert_eq!(winter, berlin(2026, 12, 26, 6, 30));
    assert_eq!(winter, utc(2026, 12, 26, 5, 30));
}

#[test]
fn next_fire_at_uses_the_zone_of_the_device() {
    let ny = jiff::tz::TimeZone::get("America/New_York").unwrap();
    // 12:00 in Berlin on 2026-12-25 is 06:00 in New York, so the next 07:00 there is that same day, 12:00 UTC.
    let now = berlin(2026, 12, 25, 12, 0);
    assert_eq!(next_fire_at(now, &ny, 7, 0, 0), Some(utc(2026, 12, 25, 12, 0)));
    assert_eq!(next_fire_at(now, &berlin_zone(), 7, 0, 0), Some(berlin(2026, 12, 26, 7, 0)));
}

#[test]
fn recomputing_after_a_ring_gives_the_next_ring_without_a_jump() {
    let tz = berlin_zone();
    // Ring of Sunday 2026-03-29 07:00 CEST (05:00 UTC): the next is Monday 07:00 CEST (05:00 UTC), not 05:00 + 24 h.
    assert_eq!(next_fire_after(utc(2026, 3, 29, 5, 0), &tz, 7, 0, 127), Some(utc(2026, 3, 30, 5, 0)));
    // Ring of Saturday 2026-03-28 07:00 CET (06:00 UTC), weekdays Mon to Fri: Monday 30 March, 07:00 CEST.
    let fired = utc(2026, 3, 28, 6, 0);
    assert_eq!(next_fire_after(fired, &tz, 7, 0, 31), Some(utc(2026, 3, 30, 5, 0)));
    // Recomputing from a ring is the same as asking for the first instant after it.
    assert_eq!(next_fire_after(fired, &tz, 7, 0, 31), next_fire_at(fired + 1, &tz, 7, 0, 31));
}

#[test]
fn retry_is_five_minutes() {
    assert_eq!(RETRY_MS, 300_000);
}

// ---- daylight saving: the gap of 29 March 2026 ----

#[test]
fn dst_gap_02_30_on_march_29_rings_at_0330() {
    // 2026-03-29 02:30 does not exist in Berlin (02:00 CET jumps to 03:00 CEST). Sunday weekly alarm at 02:30.
    let tz = berlin_zone();
    // Shortly before: 01:00 UTC is 02:00 CET on the 29th.
    let at = next_fire_at(utc(2026, 3, 29, 1, 0), &tz, 2, 30, 64).unwrap();
    // The clock shows 03:30 CEST after the jump, which is 01:30 UTC.
    assert_eq!(at, utc(2026, 3, 29, 1, 30));
    assert_eq!(at, berlin(2026, 3, 29, 3, 30));
    assert_eq!(berlin_clock(at), ("2026-03-29".to_owned(), 3, 30));
    // From Saturday 2026-03-28 12:00 CET the same result comes out.
    assert_eq!(next_fire_at(utc(2026, 3, 28, 11, 0), &tz, 2, 30, 64), Some(utc(2026, 3, 29, 1, 30)));
    // After the ring, the next Sunday is 02:30 CEST (00:30 UTC): the rule is re-applied, not 7 x 24 h added.
    let next = next_fire_after(at, &tz, 2, 30, 64).unwrap();
    assert_eq!(next, utc(2026, 4, 5, 0, 30));
    assert_eq!(berlin_clock(next), ("2026-04-05".to_owned(), 2, 30));
}

#[test]
fn dst_gap_one_time_alarm_rings_at_0330_on_march_29() {
    let tz = berlin_zone();
    assert_eq!(next_fire_at(utc(2026, 3, 29, 1, 0), &tz, 2, 30, 0), Some(utc(2026, 3, 29, 1, 30)));
}

// ---- daylight saving: the overlap of 25 October 2026 ----

#[test]
fn dst_overlap_02_30_on_october_25_takes_the_first_occurrence() {
    // 2026-10-25 02:30 happens twice in Berlin: 02:30 CEST (00:30 UTC) and 02:30 CET (01:30 UTC). The first one counts.
    let tz = berlin_zone();
    let at = next_fire_at(utc(2026, 10, 24, 10, 0), &tz, 2, 30, 64).unwrap();
    assert_eq!(at, utc(2026, 10, 25, 0, 30), "the first occurrence, CEST");
    assert_ne!(at, utc(2026, 10, 25, 1, 30), "not the second occurrence");
    assert_eq!(berlin_clock(at), ("2026-10-25".to_owned(), 2, 30));
    // Once the first occurrence has passed (02:45 CEST), the second 02:30 is not used; the next one is the day after.
    assert_eq!(next_fire_at(utc(2026, 10, 25, 0, 45), &tz, 2, 30, 127), Some(utc(2026, 10, 26, 1, 30)), "02:30 CET on the 26th");
}

#[test]
fn one_time_alarm_in_the_autumn_overlap_rings_at_the_first_0230() {
    let tz = berlin_zone();
    let at = next_fire_at(utc(2026, 10, 24, 10, 0), &tz, 2, 30, 0).unwrap();
    assert_eq!(at, utc(2026, 10, 25, 0, 30));
    assert_ne!(at, utc(2026, 10, 25, 1, 30));
}

#[test]
fn weekly_0700_keeps_local_time_across_the_march_switch() {
    // Every day at 07:00 Berlin, from Friday 2026-03-27 12:00 CET. The UTC offset changes on the 29th.
    let r = rings(utc(2026, 3, 27, 11, 0), 4, 7, 0, 127);
    assert_eq!(r[0], utc(2026, 3, 28, 6, 0), "28 March 07:00 CET = 06:00 UTC");
    assert_eq!(r[1], utc(2026, 3, 29, 5, 0), "29 March 07:00 CEST = 05:00 UTC (the switch)");
    assert_eq!(r[2], utc(2026, 3, 30, 5, 0), "30 March 07:00 CEST = 05:00 UTC");
    assert_eq!(r[3], utc(2026, 3, 31, 5, 0), "31 March 07:00 CEST = 05:00 UTC");
    for at in &r {
        let (_, h, m) = berlin_clock(*at);
        assert_eq!((h, m), (7, 0), "every ring is at 07:00 local time");
    }
}

#[test]
fn weekly_0700_keeps_local_time_across_the_october_switch() {
    // Every day at 07:00 Berlin, from Friday 2026-10-23 12:00 CEST. The offset changes back on the 25th.
    let r = rings(utc(2026, 10, 23, 10, 0), 4, 7, 0, 127);
    assert_eq!(r[0], utc(2026, 10, 24, 5, 0), "24 October 07:00 CEST = 05:00 UTC");
    assert_eq!(r[1], utc(2026, 10, 25, 6, 0), "25 October 07:00 CET = 06:00 UTC (the switch)");
    assert_eq!(r[2], utc(2026, 10, 26, 6, 0), "26 October 07:00 CET = 06:00 UTC");
    assert_eq!(r[3], utc(2026, 10, 27, 6, 0), "27 October 07:00 CET = 06:00 UTC");
    for at in &r {
        let (_, h, m) = berlin_clock(*at);
        assert_eq!((h, m), (7, 0), "every ring is at 07:00 local time");
    }
}

// ---- dst_warning ----

#[test]
fn dst_warning_02_30_every_day_before_the_october_switch() {
    let now = berlin(2026, 10, 20, 12, 0);
    assert_eq!(dst_warning(now, &berlin_zone(), 2, 30, 127), Some("dst_overlap"));
    // The warning is a property of the rule: the same rule is warned about on the day of the switch itself.
    assert_eq!(dst_warning(berlin(2026, 10, 25, 0, 30), &berlin_zone(), 2, 30, 127), Some("dst_overlap"));
}

#[test]
fn dst_warning_ends_after_the_switch_day() {
    // The next clock change after the switch is the spring one (2027-03-28): no repeated hour is pending.
    assert_eq!(dst_warning(berlin(2026, 10, 26, 12, 0), &berlin_zone(), 2, 30, 127), None);
    assert_eq!(dst_warning(berlin(2026, 12, 25, 12, 0), &berlin_zone(), 2, 30, 127), None);
}

#[test]
fn dst_warning_is_none_for_an_ordinary_time_and_for_a_day_without_switch() {
    let now = berlin(2026, 10, 20, 12, 0);
    assert_eq!(dst_warning(now, &berlin_zone(), 7, 0, 127), None, "07:00 is never doubled");
    // Monday only: the switch days are Sundays, so the Monday 02:30 never falls twice in the horizon.
    assert_eq!(dst_warning(now, &berlin_zone(), 2, 30, 1), None);
}

#[test]
fn dst_warning_one_time_only_on_the_switch_day() {
    // A one-time 02:30 on an ordinary day: no warning.
    assert_eq!(dst_warning(berlin(2026, 10, 19, 12, 0), &berlin_zone(), 2, 30, 0), None);
    // Set on the switch day before the first 02:30: its one ring is on that day, so it is warned.
    assert_eq!(dst_warning(utc(2026, 10, 25, 0, 0), &berlin_zone(), 2, 30, 0), Some("dst_overlap"));
    // After the first 02:30 has passed, the next one-time ring is another day: no warning.
    assert_eq!(dst_warning(utc(2026, 10, 25, 0, 45), &berlin_zone(), 2, 30, 0), None);
}
