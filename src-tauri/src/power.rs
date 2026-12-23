use crate::{
    desktop::Shell,
    overlay::{Hud, HudKind},
    settings::Settings,
    stats::Battery,
};
use std::{thread, time::Duration};
use tauri::{AppHandle, Manager};

const LOW_LEVELS: [u8; 2] = [20, 10];

/// Shows an alert when the charger is connected or the battery runs low.
pub fn watch(app: AppHandle, shell: Shell) -> std::io::Result<()> {
    thread::Builder::new()
        .name("beru-power".into())
        .spawn(move || {
            let mut previous = Battery::read();
            loop {
                thread::sleep(Duration::from_secs(1));
                let current = Battery::read();
                if let (Some(before), Some(now)) = (&previous, &current) {
                    if let Some(hud) = alert(before, now) {
                        if app.state::<Settings>().battery_alerts() {
                            shell.hud(hud);
                        }
                    }
                }
                previous = current;
            }
        })?;
    Ok(())
}

fn alert(before: &Battery, now: &Battery) -> Option<Hud> {
    let level = now.percent?;
    if now.plugged_in {
        return (!before.plugged_in).then_some(Hud {
            kind: HudKind::Power { low: false },
            level,
        });
    }
    let crossed = LOW_LEVELS.into_iter().any(|limit| {
        level <= limit && (before.plugged_in || before.percent.is_some_and(|was| was > limit))
    });
    crossed.then_some(Hud {
        kind: HudKind::Power { low: true },
        level,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battery(percent: u8, plugged_in: bool) -> Battery {
        Battery {
            percent: Some(percent),
            charging: plugged_in,
            plugged_in,
        }
    }

    #[test]
    fn alerts_once_when_plugged_in_and_at_each_low_level() {
        let low =
            |before, now| alert(&before, &now).map(|hud| hud.kind == HudKind::Power { low: true });
        assert_eq!(low(battery(50, false), battery(50, true)), Some(false));
        assert_eq!(low(battery(50, true), battery(51, true)), None);
        assert_eq!(low(battery(21, false), battery(20, false)), Some(true));
        assert_eq!(low(battery(20, false), battery(19, false)), None);
        assert_eq!(low(battery(11, false), battery(10, false)), Some(true));
        assert_eq!(low(battery(15, true), battery(15, false)), Some(true));
        assert_eq!(low(battery(80, true), battery(80, false)), None);
    }
}
