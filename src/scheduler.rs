//! Planification des alarmes, partagée entre le thread de veille et
//! l'interface Qt.

use crate::storage::Alarm;
use crate::timeutil::LocalNow;

#[derive(Debug, Clone)]
pub struct FireEvent {
    /// `-1` pour un snooze, sinon l'identifiant de l'alarme.
    pub alarm_id: i64,
    pub label: String,
    pub program: u8,
}

#[derive(Debug, Clone)]
pub struct SnoozeRequest {
    pub deadline_unix: i64,
    pub label: String,
    pub program: u8,
}

pub struct SharedSchedule {
    pub alarms: Vec<Alarm>,
    pub snooze: Option<SnoozeRequest>,
    /// Minute locale déjà déclenchée : évite de sonner deux fois.
    pub last_fired: Option<i64>,
}

impl SharedSchedule {
    pub fn new(alarms: Vec<Alarm>) -> Self {
        Self {
            alarms,
            snooze: None,
            last_fired: None,
        }
    }
}

pub fn alarm_matches(alarm: &Alarm, now: &LocalNow) -> bool {
    alarm.enabled
        && alarm.hour == now.hour
        && alarm.minute == now.minute
        && (alarm.days == 0 || alarm.days & (1 << now.weekday) != 0)
}

/// Renvoie l'évènement à déclencher à cet instant, s'il y en a un.
/// Un snooze arrivé à échéance est prioritaire sur les alarmes régulières.
pub fn take_due(schedule: &mut SharedSchedule, now: &LocalNow) -> Option<FireEvent> {
    if let Some(request) = schedule.snooze.as_ref() {
        if now.unix >= request.deadline_unix {
            let request = schedule.snooze.take().expect("snooze présent");
            schedule.last_fired = Some(now.minute_key);
            return Some(FireEvent {
                alarm_id: -1,
                label: request.label,
                program: request.program,
            });
        }
    }

    if schedule.last_fired == Some(now.minute_key) {
        return None;
    }

    let alarm = schedule
        .alarms
        .iter()
        .find(|alarm| alarm_matches(alarm, now))
        .cloned()?;

    schedule.last_fired = Some(now.minute_key);
    Some(FireEvent {
        alarm_id: alarm.id as i64,
        label: alarm.label,
        program: alarm.program,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: u8, minute: u8, weekday: u8) -> LocalNow {
        LocalNow {
            unix: 1_700_000_000,
            minute_key: 12_345,
            hour,
            minute,
            weekday,
        }
    }

    fn alarm(days: u8) -> Alarm {
        Alarm {
            id: 7,
            hour: 7,
            minute: 30,
            days,
            enabled: true,
            label: "Réveil".to_string(),
            program: 11,
        }
    }

    #[test]
    fn matches_weekday_and_single_shot_alarms() {
        assert!(alarm_matches(&alarm(0b0000_0010), &at(7, 30, 1)));
        assert!(!alarm_matches(&alarm(0b0000_0010), &at(7, 30, 2)));
        assert!(alarm_matches(&alarm(0), &at(7, 30, 5)));
        assert!(!alarm_matches(&alarm(0), &at(7, 31, 5)));
        let mut disabled = alarm(0);
        disabled.enabled = false;
        assert!(!alarm_matches(&disabled, &at(7, 30, 5)));
    }

    #[test]
    fn fires_once_per_minute() {
        let mut schedule = SharedSchedule::new(vec![alarm(0)]);
        assert!(take_due(&mut schedule, &at(7, 30, 3)).is_some());
        assert!(take_due(&mut schedule, &at(7, 30, 3)).is_none());
    }

    #[test]
    fn snooze_fires_then_clears() {
        let mut schedule = SharedSchedule::new(vec![]);
        schedule.snooze = Some(SnoozeRequest {
            deadline_unix: 100,
            label: "Rappel".to_string(),
            program: 9,
        });
        let mut now = at(7, 35, 3);
        now.unix = 99;
        assert!(take_due(&mut schedule, &now).is_none());
        now.unix = 100;
        let event = take_due(&mut schedule, &now).expect("snooze dû");
        assert_eq!(event.alarm_id, -1);
        assert_eq!(event.label, "Rappel");
        assert!(take_due(&mut schedule, &now).is_none());
    }
}
