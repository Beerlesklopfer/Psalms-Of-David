// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Time rules of the alarms (`docs/spec-sleep-and-alarm.md`): the next ring of an alarm in the local time of its device, the
//! repeat after an unanswered ring, and the warning for the autumn clock change. Pure functions of an instant and a time zone:
//! no database, no serde, no dependency on the David server.

/// The one repeat of an alarm nobody answered: it rings again this long after the first time (decision 2026-12-25).
pub const RETRY_MS: i64 = 5 * 60 * 1000;

/// Reads `HH:MM` (two digits each, 00:00 to 23:59). Anything else is `None`.
pub fn parse_time(s: &str) -> Option<(i8, i8)> {
    let b = s.as_bytes();
    let shape_ok = b.len() == 5 && b.iter().enumerate().all(|(i, c)| if i == 2 { *c == b':' } else { c.is_ascii_digit() });
    if !shape_ok {
        return None;
    }
    let hour: i8 = s[0..2].parse().ok()?;
    let minute: i8 = s[3..5].parse().ok()?;
    (hour < 24 && minute < 60).then_some((hour, minute))
}

/// The first instant `>= now_ms` at `hour:minute` in the zone `tz`. `weekdays` is `0` for a one-time alarm (no weekday condition,
/// so the next occurrence counts: today if it is still ahead, otherwise tomorrow), or a bit mask `1..=127` (bit 0 Monday, bit 6
/// Sunday) that picks the days.
/// This is the one function that computes a ring; every ring time is derived again from the rule (time of day, weekdays, zone),
/// never by adding 24 h or 7 days to an earlier instant, because the UTC offset changes at a daylight-saving switch.
///
/// Daylight-saving rules (binding, project owner), for one-time alarms as well:
/// - Gap (spring, e.g. 02:30 on 2026-03-29 in Europe/Berlin does not exist): the alarm rings at the time the clock shows after the
///   jump, 03:30 CEST. `to_zoned` uses jiff's `Compatible` disambiguation, which moves a skipped time forward by the length of the gap.
/// - Overlap (autumn, e.g. 02:30 on 2026-10-25 happens twice): the first occurrence (CEST, the earlier instant) counts. Also
///   `Compatible`, which takes the earlier offset for a repeated time. Once that instant has passed, the second 02:30 is not used.
///
/// `None` only if no such day exists within the next 9 days, which cannot happen for a valid mask and time.
pub fn next_fire_at(now_ms: i64, tz: &jiff::tz::TimeZone, hour: i8, minute: i8, weekdays: i64) -> Option<i64> {
    let now = jiff::Timestamp::from_millisecond(now_ms).ok()?;
    let today = now.to_zoned(tz.clone()).date();
    (0..=8i64).find_map(|days| {
        let day = today.checked_add(jiff::Span::new().days(days)).ok()?;
        let weekday_bit = 1_i64 << i64::from(day.weekday().to_monday_zero_offset());
        if weekdays != 0 && weekdays & weekday_bit == 0 {
            return None;
        }
        let at = day.at(hour, minute, 0, 0).to_zoned(tz.clone()).ok()?.timestamp().as_millisecond();
        (at >= now_ms).then_some(at)
    })
}

/// The next ring after the alarm has rung at `fired_ms`. For a repeating alarm (`weekdays` 1..=127) it asks `next_fire_at` for the
/// first instant after `fired_ms` (1 ms later), so the ring that just happened is not returned again. Like `next_fire_at`, it works
/// from the rule, not from `fired_ms` plus a span.
/// For a one-time alarm (`weekdays` 0) it returns `None`: after it has rung there is no next ring, and the caller switches the alarm
/// off.
pub fn next_fire_after(fired_ms: i64, tz: &jiff::tz::TimeZone, hour: i8, minute: i8, weekdays: i64) -> Option<i64> {
    if weekdays == 0 {
        return None;
    }
    next_fire_at(fired_ms.saturating_add(1), tz, hour, minute, weekdays)
}

/// `Some("dst_overlap")` if the rule falls twice on a day of the next clock change of the zone, and that change is the autumn one
/// (the clock is set back, so the hour repeats). The weekdays must allow that day, and the time of day must be one of the two
/// occurrences of the repeated hour (`next_fire_at` rings only at the first). Once that change has passed, the next clock change is
/// the spring one (no repeated hour), so the warning is gone until the next autumn change comes into view. It is a property of the
/// rule, so it does not depend on the last ring; a disabled alarm gets it too.
/// A one-time alarm (`weekdays` 0) has no rule to fall twice: it gets the warning only if its one ring is on that day.
pub fn dst_warning(now_ms: i64, tz: &jiff::tz::TimeZone, hour: i8, minute: i8, weekdays: i64) -> Option<&'static str> {
    let now = jiff::Timestamp::from_millisecond(now_ms).ok()?;
    let next = tz.following(now).next()?;
    if next.offset().seconds() >= tz.to_offset(now).seconds() {
        return None;
    }
    let day = next.timestamp().to_zoned(tz.clone()).date();
    if weekdays == 0 {
        let ring = next_fire_at(now_ms, tz, hour, minute, 0)?;
        if jiff::Timestamp::from_millisecond(ring).ok()?.to_zoned(tz.clone()).date() != day {
            return None;
        }
    }
    let weekday_bit = 1_i64 << i64::from(day.weekday().to_monday_zero_offset());
    if weekdays != 0 && weekdays & weekday_bit == 0 {
        return None;
    }
    let wall = day.at(hour, minute, 0, 0);
    matches!(tz.to_ambiguous_zoned(wall).offset(), jiff::tz::AmbiguousOffset::Fold { .. }).then_some("dst_overlap")
}
