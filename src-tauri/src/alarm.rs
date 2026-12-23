use serde::{Deserialize, Serialize};
use std::{
    sync::{Condvar, Mutex},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

const LONGEST_MS: u64 = (24 * 60 * 60 - 1) * 1_000;
const SNOOZE_MS: u64 = 5 * 60_000;

/// Waits do not advance while the PC sleeps, so recheck the wall clock this often.
const MAX_WAIT: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Idle,
    Running,
    Paused,
    Ringing,
}

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub state: State,
    length_ms: u64,
    remaining_ms: u64,
    deadline_ms: Option<u64>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Start { ms: u64 },
    Pause,
    Resume,
    Add { ms: u64 },
    Snooze,
    Stop,
}

type Listener = Box<dyn Fn(Snapshot, bool) + Send + Sync>;

pub struct Alarm {
    timer: Mutex<Snapshot>,
    changed: Condvar,
    listener: Listener,
}

impl Alarm {
    /// `listener` runs after each change. Its flag is set when ringing starts or stops.
    pub fn new(listener: impl Fn(Snapshot, bool) + Send + Sync + 'static) -> Self {
        Self {
            timer: Mutex::default(),
            changed: Condvar::new(),
            listener: Box::new(listener),
        }
    }

    pub fn update(&self, action: Option<Action>) -> Snapshot {
        let mut timer = self.timer.lock().unwrap();
        let before = *timer;
        timer.update(action, now_ms());
        if action.is_some() || before.state != timer.state {
            let ring_changed = (before.state == State::Ringing) != (timer.state == State::Ringing);
            // Called under the lock so that listeners see changes in order.
            (self.listener)(*timer, ring_changed);
            self.changed.notify_all();
        }
        *timer
    }

    /// Blocks until the running deadline is due for another check.
    fn wait(&self) {
        let timer = self.timer.lock().unwrap();
        match timer.deadline_ms {
            Some(deadline) => {
                let left = Duration::from_millis(deadline.saturating_sub(now_ms()));
                if !left.is_zero() {
                    let _timer = self.changed.wait_timeout(timer, left.min(MAX_WAIT));
                }
            }
            None => {
                let _timer = self
                    .changed
                    .wait_while(timer, |timer| timer.deadline_ms.is_none());
            }
        }
    }
}

/// Rings on time even when no panel is open.
pub fn watch(app: AppHandle) -> std::io::Result<()> {
    thread::Builder::new()
        .name("beru-alarm".into())
        .spawn(move || {
            let alarm = app.state::<Alarm>();
            loop {
                alarm.wait();
                alarm.update(None);
            }
        })?;
    Ok(())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

impl Snapshot {
    /// Time left right now, not at the last change.
    pub fn remaining(&self) -> u64 {
        self.deadline_ms
            .map_or(self.remaining_ms, |end| end.saturating_sub(now_ms()))
    }

    /// The length in words, such as "1 hr 30 min alarm".
    pub fn label(&self) -> String {
        let seconds = self.length_ms / 1_000;
        let mut label = String::new();
        for (amount, unit) in [
            (seconds / 3_600, "hr"),
            (seconds / 60 % 60, "min"),
            (seconds % 60, "sec"),
        ] {
            if amount > 0 {
                label += &format!("{amount} {unit} ");
            }
        }
        label + "alarm"
    }

    fn update(&mut self, action: Option<Action>, now: u64) {
        if let Some(deadline) = self.deadline_ms {
            self.remaining_ms = deadline.saturating_sub(now);
            if self.remaining_ms == 0 {
                self.state = State::Ringing;
                self.deadline_ms = None;
            }
        }
        match (action, self.state) {
            (Some(Action::Start { ms }), _) => self.start(ms, now),
            (Some(Action::Snooze), State::Ringing) => self.start(SNOOZE_MS, now),
            (Some(Action::Pause), State::Running) => {
                self.state = State::Paused;
                self.deadline_ms = None;
            }
            (Some(Action::Resume), State::Paused) => {
                self.state = State::Running;
                self.deadline_ms = Some(now + self.remaining_ms);
            }
            (Some(Action::Add { ms }), State::Running | State::Paused) => {
                let ms = ms.min(LONGEST_MS.saturating_sub(self.remaining_ms));
                self.remaining_ms += ms;
                self.length_ms += ms;
                if let Some(deadline) = &mut self.deadline_ms {
                    *deadline += ms;
                }
            }
            (Some(Action::Stop), _) => *self = Self::default(),
            _ => {}
        }
    }

    fn start(&mut self, ms: u64, now: u64) {
        let ms = ms.clamp(1_000, LONGEST_MS);
        *self = Self {
            state: State::Running,
            length_ms: ms,
            remaining_ms: ms,
            deadline_ms: Some(now + ms),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{mpsc, Arc};

    #[test]
    fn alarm_rings_at_its_deadline_until_stopped_or_snoozed() {
        let mut alarm = Snapshot::default();
        alarm.update(Some(Action::Start { ms: 5_000 }), 1_000);
        alarm.update(None, 5_999);
        assert!(alarm.state == State::Running && alarm.remaining_ms == 1);
        alarm.update(None, 6_000);
        assert_eq!(alarm.state, State::Ringing);
        alarm.update(None, 900_000);
        assert_eq!(alarm.state, State::Ringing);
        alarm.update(Some(Action::Snooze), 900_000);
        assert_eq!(alarm.deadline_ms, Some(900_000 + SNOOZE_MS));
        alarm.update(Some(Action::Stop), 900_001);
        assert!(alarm.state == State::Idle && alarm.deadline_ms.is_none());
    }

    #[test]
    fn paused_alarms_wait_and_accept_more_time() {
        let mut alarm = Snapshot::default();
        alarm.update(Some(Action::Start { ms: 60_000 }), 0);
        alarm.update(Some(Action::Pause), 20_000);
        alarm.update(Some(Action::Add { ms: 60_000 }), 500_000);
        assert!(alarm.state == State::Paused && alarm.remaining_ms == 100_000);
        alarm.update(Some(Action::Resume), 600_000);
        assert_eq!(alarm.deadline_ms, Some(700_000));
        alarm.update(Some(Action::Add { ms: u64::MAX }), 600_000);
        assert_eq!(alarm.remaining_ms, LONGEST_MS);
    }

    #[test]
    fn labels_name_only_the_units_in_use() {
        for (ms, label) in [
            (5_000, "5 sec alarm"),
            (1_800_000, "30 min alarm"),
            (3_600_000, "1 hr alarm"),
            (5_415_000, "1 hr 30 min 15 sec alarm"),
        ] {
            let mut alarm = Snapshot::default();
            alarm.start(ms, 0);
            assert_eq!(alarm.label(), label);
        }
    }

    #[test]
    fn waiting_wakes_for_a_start_and_reports_ringing_once() {
        let (sender, receiver) = mpsc::channel();
        let alarm = Arc::new(Alarm::new(move |alarm, ring_changed| {
            if ring_changed {
                let _ = sender.send(alarm.state);
            }
        }));
        let worker = alarm.clone();
        thread::spawn(move || loop {
            worker.wait();
            worker.update(None);
        });
        thread::sleep(Duration::from_millis(50));
        alarm.update(Some(Action::Start { ms: 1_000 }));
        assert_eq!(
            receiver.recv_timeout(Duration::from_secs(5)),
            Ok(State::Ringing)
        );
        assert!(receiver.recv_timeout(Duration::from_millis(200)).is_err());
        alarm.update(Some(Action::Stop));
        assert_eq!(receiver.try_recv(), Ok(State::Idle));
    }
}
