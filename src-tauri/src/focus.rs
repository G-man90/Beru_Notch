use serde::{Deserialize, Serialize};
use std::{
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Focus,
    Break,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    phase: Phase,
    remaining_ms: u64,
    deadline_ms: Option<u64>,
    focus_minutes: u64,
    break_minutes: u64,
    completed: u32,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Start,
    Pause,
    Reset,
    Skip,
    Durations { focus: u64, rest: u64 },
}

pub struct Focus(Mutex<Snapshot>);

impl Default for Focus {
    fn default() -> Self {
        Self(Mutex::new(Snapshot {
            phase: Phase::Focus,
            remaining_ms: 25 * 60_000,
            deadline_ms: None,
            focus_minutes: 25,
            break_minutes: 5,
            completed: 0,
        }))
    }
}

impl Focus {
    pub fn update(&self, action: Option<Action>) -> Snapshot {
        let mut timer = self.0.lock().unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        if let Some(deadline) = timer.deadline_ms {
            timer.remaining_ms = deadline.saturating_sub(now);
            if timer.remaining_ms == 0 {
                if matches!(timer.phase, Phase::Focus) {
                    timer.completed = timer.completed.saturating_add(1);
                }
                timer.advance();
            }
        }
        match action {
            Some(Action::Start) => timer.deadline_ms = Some(now + timer.remaining_ms),
            Some(Action::Pause) => timer.deadline_ms = None,
            Some(Action::Reset) => timer.reset(),
            Some(Action::Skip) => timer.advance(),
            Some(Action::Durations { focus, rest }) => {
                timer.focus_minutes = focus.clamp(1, 180);
                timer.break_minutes = rest.clamp(1, 90);
                timer.reset();
            }
            None => {}
        }
        timer.clone()
    }
}

impl Snapshot {
    fn reset(&mut self) {
        self.deadline_ms = None;
        self.remaining_ms = match self.phase {
            Phase::Focus => self.focus_minutes,
            Phase::Break => self.break_minutes,
        } * 60_000;
    }

    fn advance(&mut self) {
        self.phase = match self.phase {
            Phase::Focus => Phase::Break,
            Phase::Break => Phase::Focus,
        };
        self.reset();
    }
}
