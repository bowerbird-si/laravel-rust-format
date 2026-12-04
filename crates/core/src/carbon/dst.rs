//! PHP's daylight-saving flag, whichever way the host's time zone data was compiled.
//!
//! The IANA database gives a few zones negative daylight saving time. Ireland's winter time
//! since 1971 is "daylight saving" one hour behind its standard Irish Standard Time. Morocco and
//! Western Sahara's Ramadan time since 2018, Namibia's winter time (1994 to 2017) and
//! Czechoslovakia's winter of 1946–47 have the same shape. Compiled in the default "vanguard" form,
//! those periods carry the DST flag. In the "rearguard" form, which some distributions ship and
//! Jiff's bundled database uses, the flag sits on the other half of the year. PHP's bundled
//! timezonedb follows the vanguard form, so `format('I')`, `$date->dst` and the DST corrections in
//! `diff()` read the flag through [`php_is_dst`] rather than straight from Jiff.
//!
//! Within each listed period the two forms have the same offsets and opposite flags. The host's form
//! is detected per zone, at a reference instant whose vanguard flag is known, and the flag is
//! inverted when the host's data is rearguard.

use jiff::Timestamp;
use jiff::tz::TimeZone;

/// A period in which some zones have negative daylight saving time in the vanguard form.
struct NegativeDstPeriod {
    /// IANA names (and backward-compatible links) of the zones.
    zones: &'static [&'static str],
    /// First Unix second of the period.
    start: i64,
    /// First Unix second after the period, or `None` while it is still in force.
    end: Option<i64>,
    /// An instant inside the period whose vanguard DST flag is `reference_is_dst`.
    reference: i64,
    reference_is_dst: bool,
}

const PERIODS: &[NegativeDstPeriod] = &[
    // 1971-10-31T02:00Z onwards; 2000-01-15 is winter (GMT), DST in vanguard form.
    NegativeDstPeriod {
        zones: &["Europe/Dublin", "Eire"],
        start: 57_722_400,
        end: None,
        reference: 947_937_600,
        reference_is_dst: true,
    },
    // 2018-10-28T02:00Z onwards; 2019-01-15 is standard +01:00 in vanguard form.
    NegativeDstPeriod {
        zones: &["Africa/Casablanca", "Africa/El_Aaiun"],
        start: 1_540_692_000,
        end: None,
        reference: 1_547_553_600,
        reference_is_dst: false,
    },
    // 1994-03-20T22:00Z to 2017-10-23T22:00Z; 2000-07-15 is winter (WAT), DST in vanguard form.
    NegativeDstPeriod {
        zones: &["Africa/Windhoek"],
        start: 764_200_800,
        end: Some(1_508_796_000),
        reference: 963_662_400,
        reference_is_dst: true,
    },
    // 1946-12-01T02:00Z to 1947-02-23T02:00Z; 1947-01-15 is GMT, DST in vanguard form.
    NegativeDstPeriod {
        zones: &["Europe/Prague", "Europe/Bratislava"],
        start: -728_517_600,
        end: Some(-721_260_000),
        reference: -724_593_600,
        reference_is_dst: true,
    },
];

/// The DST flag PHP reports for `zone` at `timestamp` (`date('I')`, `$date->dst`).
pub(crate) fn php_is_dst(zone: &TimeZone, timestamp: Timestamp) -> bool {
    is_dst_named(zone.iana_name(), zone, timestamp)
}

fn is_dst_named(name: Option<&str>, zone: &TimeZone, timestamp: Timestamp) -> bool {
    let flag = zone.to_offset_info(timestamp).dst().is_dst();
    let Some(name) = name else {
        return flag;
    };
    let second = timestamp.as_second();
    let period = PERIODS.iter().find(|period| {
        period.zones.iter().any(|zone| zone.eq_ignore_ascii_case(name))
            && second >= period.start
            && period.end.is_none_or(|end| second < end)
    });
    let Some(period) = period else {
        return flag;
    };
    let Ok(reference) = Timestamp::from_second(period.reference) else {
        return flag;
    };
    let host_is_rearguard = zone.to_offset_info(reference).dst().is_dst() != period.reference_is_dst;
    flag != host_is_rearguard
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(second: i64) -> Timestamp {
        Timestamp::from_second(second).unwrap()
    }

    /// Ireland's rules as POSIX strings in both forms: winter GMT is DST in vanguard form.
    fn dublin_forms() -> [TimeZone; 2] {
        [
            TimeZone::posix("IST-1GMT0,M10.5.0,M3.5.0/1").unwrap(),
            TimeZone::posix("GMT0IST,M3.5.0/1,M10.5.0").unwrap(),
        ]
    }

    #[test]
    fn both_forms_report_the_vanguard_flag() {
        let winter = at(1_767_225_600); // 2026-01-01T00:00Z
        let summer = at(1_782_864_000); // 2026-07-01T00:00Z
        for zone in dublin_forms() {
            assert!(is_dst_named(Some("Europe/Dublin"), &zone, winter));
            assert!(!is_dst_named(Some("Europe/Dublin"), &zone, summer));
        }
    }

    #[test]
    fn unnamed_and_unlisted_zones_keep_the_host_flag() {
        let [_, rearguard] = dublin_forms();
        let winter = at(1_767_225_600);
        assert!(!is_dst_named(None, &rearguard, winter));
        assert!(!is_dst_named(Some("Europe/London"), &rearguard, winter));
    }

    #[test]
    fn instants_before_the_period_keep_the_host_flag() {
        let [_, rearguard] = dublin_forms();
        assert!(!is_dst_named(Some("Europe/Dublin"), &rearguard, at(31_536_000))); // 1971-01-01
    }

    #[test]
    fn system_dublin_matches_php() {
        let Ok(zone) = TimeZone::get("Europe/Dublin") else {
            return;
        };
        assert!(php_is_dst(&zone, at(1_767_225_600)));
        assert!(!php_is_dst(&zone, at(1_782_864_000)));
    }
}
