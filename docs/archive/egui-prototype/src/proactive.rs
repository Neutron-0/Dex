//! Proactive companion engine — ergonomics stretch reminders, battery alerts, and Pomodoro focus sprints.

use std::time::{Duration, Instant};

/// Status of the Pomodoro focus timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PomodoroState {
    Inactive,
    Focusing {
        started_at: Instant,
        duration: Duration,
    },
    BreakTime {
        started_at: Instant,
        duration: Duration,
    },
}

/// Proactive alert dispatched to the UI / speech balloon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProactiveAlert {
    BreakReminder(String),
    BatteryLow(String),
    PomodoroComplete(String),
}

/// The proactive companion engine tracking user fatigue, battery, and focus.
pub struct ProactiveEngine {
    pub last_interaction: Instant,
    pub session_start: Instant,
    pub break_interval: Duration,
    pub last_break_alert: Option<Instant>,
    pub last_battery_alert: Option<Instant>,
    pub pomodoro: PomodoroState,
    pub completed_pomodoros: u32,
}

impl Default for ProactiveEngine {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            last_interaction: now,
            session_start: now,
            break_interval: Duration::from_secs(50 * 60), // 50 mins default
            last_break_alert: None,
            last_battery_alert: None,
            pomodoro: PomodoroState::Inactive,
            completed_pomodoros: 0,
        }
    }
}

impl ProactiveEngine {
    /// Update activity timestamp on user input.
    pub fn touch(&mut self) {
        self.last_interaction = Instant::now();
    }

    /// Start a new Pomodoro focus sprint.
    pub fn start_pomodoro(&mut self, work_mins: u32) {
        self.pomodoro = PomodoroState::Focusing {
            started_at: Instant::now(),
            duration: Duration::from_secs((work_mins as u64) * 60),
        };
    }

    /// Stop/cancel the current Pomodoro sprint.
    pub fn stop_pomodoro(&mut self) {
        self.pomodoro = PomodoroState::Inactive;
    }

    /// Periodic tick checking proactive conditions (call every ~1s or frame).
    pub fn tick(&mut self, break_mins: u32) -> Option<ProactiveAlert> {
        let now = Instant::now();

        // ── 1. Pomodoro Timer Check ──
        match self.pomodoro {
            PomodoroState::Focusing { started_at, duration } => {
                if now.duration_since(started_at) >= duration {
                    self.completed_pomodoros += 1;
                    // Transition to 5-minute break
                    self.pomodoro = PomodoroState::BreakTime {
                        started_at: now,
                        duration: Duration::from_secs(5 * 60),
                    };
                    return Some(ProactiveAlert::PomodoroComplete(
                        "Focus sprint completed. Great work. Take a 5-minute rest break.".to_string(),
                    ));
                }
            }
            PomodoroState::BreakTime { started_at, duration } => {
                if now.duration_since(started_at) >= duration {
                    self.pomodoro = PomodoroState::Inactive;
                    return Some(ProactiveAlert::PomodoroComplete(
                        "Rest break finished. Ready for your next focus session.".to_string(),
                    ));
                }
            }
            PomodoroState::Inactive => {}
        }

        // ── 2. Ergonomics Break Reminder ──
        if break_mins > 0 {
            let interval = Duration::from_secs((break_mins as u64) * 60);
            let active_duration = now.duration_since(self.session_start);

            if active_duration >= interval {
                let should_alert = match self.last_break_alert {
                    Some(last) => now.duration_since(last) >= interval,
                    None => true,
                };

                if should_alert {
                    self.last_break_alert = Some(now);
                    return Some(ProactiveAlert::BreakReminder(format!(
                        "You have been active for {} minutes. Consider taking a short posture and stretch break.",
                        break_mins
                    )));
                }
            }
        }

        // ── 3. Battery Guard (<20% alert) ──
        if let Some(battery_info) = crate::system::get_battery_stats_opt() {
            if battery_info.percentage <= 20 && !battery_info.is_charging {
                let should_alert = match self.last_battery_alert {
                    Some(last) => now.duration_since(last) >= Duration::from_secs(1800), // 30 mins
                    None => true,
                };

                if should_alert {
                    self.last_battery_alert = Some(now);
                    return Some(ProactiveAlert::BatteryLow(format!(
                        "Battery level is at {}%. Connect your power adapter soon.",
                        battery_info.percentage
                    )));
                }
            }
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pomodoro_lifecycle() {
        let mut engine = ProactiveEngine::default();
        assert_eq!(engine.pomodoro, PomodoroState::Inactive);
        engine.start_pomodoro(25);
        assert!(matches!(engine.pomodoro, PomodoroState::Focusing { .. }));
        engine.stop_pomodoro();
        assert_eq!(engine.pomodoro, PomodoroState::Inactive);
    }

    #[test]
    fn break_reminder_disabled_when_zero() {
        let mut engine = ProactiveEngine::default();
        assert!(engine.tick(0).is_none());
    }
}
