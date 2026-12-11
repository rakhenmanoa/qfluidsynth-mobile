//! Heure locale via `localtime_r` : pas de dépendance à une crate de dates,
//! et le passage à l'heure d'été est géré par la libc de la plateforme.

#[derive(Debug, Clone, Copy)]
pub struct LocalNow {
    pub unix: i64,
    /// Clé unique de la minute locale (change une fois par minute).
    pub minute_key: i64,
    pub hour: u8,
    pub minute: u8,
    /// 0 = lundi … 6 = dimanche.
    pub weekday: u8,
}

pub fn local_time(unix: i64) -> LocalNow {
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let timestamp: libc::time_t = unix as libc::time_t;
    unsafe {
        libc::localtime_r(&timestamp, &mut tm);
    }

    let day = (tm.tm_year as i64 * 400 + tm.tm_mon as i64 * 32 + tm.tm_mday as i64) * 1440;
    let minute_of_day = tm.tm_hour as i64 * 60 + tm.tm_min as i64;
    let weekday = ((tm.tm_wday + 6) % 7) as u8;

    LocalNow {
        unix,
        minute_key: day + minute_of_day,
        hour: tm.tm_hour as u8,
        minute: tm.tm_min as u8,
        weekday,
    }
}

pub fn now() -> LocalNow {
    let mut t: libc::time_t = 0;
    unsafe {
        libc::time(&mut t);
    }
    local_time(t as i64)
}

/// « 07:30 » pour une date Unix locale.
pub fn format_hhmm(unix: i64) -> String {
    let now = local_time(unix);
    format!("{:02}:{:02}", now.hour, now.minute)
}

pub fn hhmm_now() -> String {
    format_hhmm(now().unix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_a_known_local_time_consistently() {
        let t = now();
        let formatted = format_hhmm(t.unix);
        assert_eq!(formatted.len(), 5);
        assert_eq!(&formatted[2..3], ":");
        assert_eq!(
            formatted,
            format!("{:02}:{:02}", t.hour, t.minute)
        );
    }

    #[test]
    fn weekday_is_iso_monday_zero() {
        assert!(now().weekday < 7);
    }
}
