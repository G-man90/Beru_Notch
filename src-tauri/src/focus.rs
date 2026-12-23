use serde::{Deserialize, Serialize};
use std::{
    sync::{Condvar, Mutex},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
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

/// Waits do not advance while the PC sleeps, so recheck the wall clock this often.
const MAX_WAIT: Duration = Duration::from_secs(15);

pub struct Focus {
    timer: Mutex<Snapshot>,
    changed: Condvar,
    finished: Box<dyn Fn(Phase) + Send + Sync>,
}

impl Focus {
    /// `finished` runs once for each phase that reaches its deadline.
    pub fn new(finished: impl Fn(Phase) + Send + Sync + 'static) -> Self {
        Self {
            timer: Mutex::new(Snapshot {
                phase: Phase::Focus,
                remaining_ms: 25 * 60_000,
                deadline_ms: None,
                focus_minutes: 25,
                break_minutes: 5,
                completed: 0,
            }),
            changed: Condvar::new(),
            finished: Box::new(finished),
        }
    }

    pub fn update(&self, action: Option<Action>) -> Snapshot {
        let mut timer = self.timer.lock().unwrap();
        let finished = timer.update(action, now_ms());
        let snapshot = timer.clone();
        drop(timer);
        self.changed.notify_all();
        if let Some(phase) = finished {
            (self.finished)(phase);
        }
        snapshot
    }

    /// Blocks while paused, or until the running deadline is due for another check.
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

/// Finishes phases on time even when no panel is open to poll the timer.
pub fn watch(app: AppHandle) -> std::io::Result<()> {
    thread::Builder::new()
        .name("beru-focus".into())
        .spawn(move || {
            let focus = app.state::<Focus>();
            loop {
                focus.wait();
                focus.update(None);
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
    fn update(&mut self, action: Option<Action>, now: u64) -> Option<Phase> {
        let mut finished = None;
        if let Some(deadline) = self.deadline_ms {
            self.remaining_ms = deadline.saturating_sub(now);
            if self.remaining_ms == 0 {
                finished = Some(self.phase);
                if self.phase == Phase::Focus {
                    self.completed = self.completed.saturating_add(1);
                }
                self.advance();
            }
        }
        match action {
            Some(Action::Start) => self.deadline_ms = Some(now + self.remaining_ms),
            Some(Action::Pause) => self.deadline_ms = None,
            Some(Action::Reset) => self.reset(),
            Some(Action::Skip) => self.advance(),
            Some(Action::Durations { focus, rest }) => {
                self.focus_minutes = focus.clamp(1, 180);
                self.break_minutes = rest.clamp(1, 90);
                self.reset();
            }
            None => {}
        }
        finished
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{mpsc, Arc};

    #[test]
    fn each_phase_finishes_once_at_its_deadline() {
        let focus = Focus::new(|_| {});
        let mut timer = focus.timer.lock().unwrap();
        assert_eq!(timer.update(Some(Action::Start), 1_000), None);
        let end = timer.deadline_ms.unwrap();
        assert_eq!(timer.update(None, end - 1), None);
        assert_eq!(timer.update(None, end), Some(Phase::Focus));
        assert_eq!(timer.update(None, end + 1), None);
        assert_eq!((timer.completed, timer.phase), (1, Phase::Break));
        timer.update(Some(Action::Start), end);
        let end = timer.deadline_ms.unwrap();
        assert_eq!(timer.update(None, end), Some(Phase::Break));
        assert_eq!((timer.completed, timer.phase), (1, Phase::Focus));
    }

    #[test]
    fn pausing_or_skipping_does_not_finish_a_phase() {
        let focus = Focus::new(|_| {});
        let mut timer = focus.timer.lock().unwrap();
        timer.update(Some(Action::Start), 1_000);
        assert_eq!(timer.update(Some(Action::Pause), 2_000), None);
        assert_eq!(timer.update(None, u64::MAX), None);
        timer.update(Some(Action::Start), 3_000);
        assert_eq!(timer.update(Some(Action::Skip), 4_000), None);
        assert_eq!(timer.completed, 0);
    }

    #[test]
    fn waiting_wakes_for_a_start_and_reports_the_finished_phase() {
        let (sender, receiver) = mpsc::channel();
        let focus = Arc::new(Focus::new(move |phase| {
            let _ = sender.send(phase);
        }));
        let worker = focus.clone();
        thread::spawn(move || loop {
            worker.wait();
            worker.update(None);
        });
        thread::sleep(Duration::from_millis(50));
        focus.timer.lock().unwrap().remaining_ms = 120;
        focus.update(Some(Action::Start));
        assert_eq!(
            receiver.recv_timeout(Duration::from_secs(5)),
            Ok(Phase::Focus)
        );
        assert!(receiver.recv_timeout(Duration::from_millis(200)).is_err());
    }
}
