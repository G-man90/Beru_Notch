use crate::{desktop::Shell, settings::Settings};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

/// Extensions that browsers give to unfinished files.
const PARTIAL: [&str; 3] = [".crdownload", ".part", ".opdownload"];

/// A file that has not grown for this long is paused or abandoned.
const STALLED: Duration = Duration::from_secs(6);
const HISTORY: usize = 40;

pub struct Progress {
    pub name: String,
    pub received: u64,
    pub speed: u64,
    /// Recent speeds in bytes per second, oldest first.
    pub history: Vec<f32>,
}

/// Follows the unfinished files that browsers write to the Downloads folder.
pub fn watch(app: AppHandle, shell: Shell, folder: PathBuf) -> std::io::Result<()> {
    thread::Builder::new()
        .name("beru-downloads".into())
        .spawn(move || {
            let mut tracker = Tracker::default();
            let mut names = HashSet::new();
            let mut listed = None;
            let mut showing = false;
            loop {
                if app.state::<Settings>().download_progress() {
                    let modified = fs::metadata(&folder).and_then(|data| data.modified()).ok();
                    let mut added = Vec::new();
                    // Creating, renaming, or deleting a file changes the folder's own time.
                    if modified.is_none() || modified != listed {
                        listed = modified;
                        let current = list(&folder);
                        added = current.difference(&names).cloned().collect();
                        names = current;
                    }
                    let size =
                        |name: &str| fs::metadata(folder.join(name)).ok().map(|data| data.len());
                    let partial: Vec<_> = names
                        .iter()
                        .filter(|name| stem(name).is_some())
                        .filter_map(|name| Some((name.clone(), size(name)?)))
                        .collect();
                    let now = Instant::now();
                    for (name, received) in tracker.observe(now, &partial) {
                        if let Some(file) = finished_file(&name, received, &added, size) {
                            shell.downloaded(file);
                        }
                    }
                    let progress = tracker.progress(now);
                    if showing || progress.is_some() {
                        showing = progress.is_some();
                        shell.downloads(progress);
                    }
                } else if showing || listed.is_some() {
                    tracker = Tracker::default();
                    listed = None;
                    showing = false;
                    shell.downloads(None);
                }
                thread::sleep(Duration::from_secs(if showing { 1 } else { 2 }));
            }
        })?;
    Ok(())
}

fn list(folder: &Path) -> HashSet<String> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect()
}

/// The name without its unfinished-file extension.
fn stem(name: &str) -> Option<&str> {
    PARTIAL
        .iter()
        .find_map(|extension| name.strip_suffix(extension))
}

/// Firefox writes "name.Ab12Cd34.zip.part" for "name.zip".
fn without_token(stem: &str) -> Option<String> {
    let (rest, extension) = stem.rsplit_once('.')?;
    let (name, token) = rest.rsplit_once('.')?;
    (token.len() == 8 && token.chars().all(|char| char.is_ascii_alphanumeric()))
        .then(|| format!("{name}.{extension}"))
}

/// Chrome and Edge use a placeholder until they know the final name.
fn unnamed(stem: &str) -> bool {
    stem.starts_with("Unconfirmed ")
}

fn display_name(partial: &str) -> String {
    match stem(partial) {
        Some(stem) if unnamed(stem) => "Downloading".into(),
        Some(stem) if partial.ends_with(".part") => {
            without_token(stem).unwrap_or_else(|| stem.into())
        }
        Some(stem) => stem.into(),
        None => partial.into(),
    }
}

/// Finds the completed file. A cancelled download leaves none.
fn finished_file(
    partial: &str,
    received: u64,
    added: &[String],
    size: impl Fn(&str) -> Option<u64>,
) -> Option<String> {
    let complete = |name: &String| size(name).is_some_and(|size| size > 0 && size >= received);
    let stem = stem(partial)?;
    if unnamed(stem) {
        return added
            .iter()
            .find(|name| self::stem(name).is_none() && complete(name))
            .cloned();
    }
    [Some(display_name(partial)), Some(stem.to_owned())]
        .into_iter()
        .flatten()
        .find(complete)
}

struct Partial {
    size: u64,
    grew: Option<Instant>,
}

#[derive(Default)]
struct Tracker {
    files: HashMap<String, Partial>,
    history: VecDeque<f32>,
    observed: Option<Instant>,
}

impl Tracker {
    /// Records the unfinished files and returns those that were active and are now gone.
    fn observe(&mut self, now: Instant, partial: &[(String, u64)]) -> Vec<(String, u64)> {
        let mut previous = std::mem::take(&mut self.files);
        let mut grown = 0;
        let mut fresh = Vec::new();
        for (name, size) in partial {
            if let Some(mut file) = previous.remove(name) {
                if *size > file.size {
                    grown += size - file.size;
                    file.grew = Some(now);
                }
                file.size = *size;
                self.files.insert(name.clone(), file);
            } else {
                fresh.push((name, *size));
            }
        }
        for (name, size) in fresh {
            // The browser renames its unfinished file once it knows the final name.
            let renamed = previous
                .iter()
                .find(|(_, file)| file.grew.is_some() && size >= file.size)
                .map(|(name, _)| name.clone());
            let before = renamed
                .and_then(|name| previous.remove(&name))
                .map_or(0, |file| file.size);
            // Files left over from before BERU started count only once they grow.
            let grew = self.observed.map(|_| now);
            if grew.is_some() {
                grown += size - before;
            }
            self.files.insert(name.clone(), Partial { size, grew });
        }
        if let Some(observed) = self.observed {
            let elapsed = now.duration_since(observed).as_secs_f32().max(0.1);
            self.history.push_back(grown as f32 / elapsed);
            if self.history.len() > HISTORY {
                self.history.pop_front();
            }
        }
        self.observed = Some(now);
        previous
            .into_iter()
            .filter(|(_, file)| file.grew.is_some())
            .map(|(name, file)| (name, file.size))
            .collect()
    }

    fn progress(&mut self, now: Instant) -> Option<Progress> {
        let active: Vec<_> = self
            .files
            .iter()
            .filter(|(_, file)| {
                file.grew
                    .is_some_and(|grew| now.duration_since(grew) < STALLED)
            })
            .collect();
        let name = match active.as_slice() {
            [] => {
                self.history.clear();
                return None;
            }
            [(name, _)] => display_name(name),
            files => format!("{} downloads", files.len()),
        };
        let recent = self.history.len().min(3);
        let speed = self.history.iter().rev().take(3).sum::<f32>() / recent.max(1) as f32;
        Some(Progress {
            name,
            received: active.iter().map(|(_, file)| file.size).sum(),
            speed: speed as u64,
            history: self.history.iter().copied().collect(),
        })
    }
}

/// Formats a size the way Windows does, such as "42 MB" or "1.24 GB".
pub fn amount(bytes: u64) -> String {
    let mut value = bytes as f64;
    let mut unit = "B";
    for next in ["KB", "MB", "GB", "TB"] {
        if value < 1_000.0 {
            break;
        }
        value /= 1_024.0;
        unit = next;
    }
    let decimals = match unit {
        "GB" | "TB" => 2,
        "MB" if value < 10.0 => 1,
        _ => 0,
    };
    format!("{value:.decimals$} {unit}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(list: &[(&str, u64)]) -> Vec<(String, u64)> {
        list.iter()
            .map(|(name, size)| (name.to_string(), *size))
            .collect()
    }

    #[test]
    fn follows_a_download_through_its_rename_and_finish() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut tracker = Tracker::default();
        let old = ("old.zip.crdownload", 900);
        tracker.observe(at(0), &files(&[old]));
        assert!(tracker.progress(at(0)).is_none());

        tracker.observe(at(1), &files(&[old, ("Unconfirmed 7.crdownload", 1_000)]));
        assert_eq!(tracker.progress(at(1)).unwrap().name, "Downloading");
        let gone = tracker.observe(at(2), &files(&[old, ("a.iso.crdownload", 3_000)]));
        assert!(gone.is_empty());
        let progress = tracker.progress(at(2)).unwrap();
        assert_eq!(
            (progress.name.as_str(), progress.received),
            ("a.iso", 3_000)
        );
        assert_eq!(progress.history, [1_000.0, 2_000.0]);

        let gone = tracker.observe(at(3), &files(&[old]));
        assert_eq!(gone, files(&[("a.iso.crdownload", 3_000)]));
        assert!(tracker.progress(at(3)).is_none());
    }

    #[test]
    fn hides_a_paused_download_until_it_grows_again() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut tracker = Tracker::default();
        tracker.observe(at(0), &[]);
        tracker.observe(at(1), &files(&[("a.zip.part", 10)]));
        tracker.observe(at(8), &files(&[("a.zip.part", 10)]));
        assert!(tracker.progress(at(8)).is_none());
        tracker.observe(at(9), &files(&[("a.zip.part", 20)]));
        assert_eq!(tracker.progress(at(9)).unwrap().name, "a.zip");
    }

    #[test]
    fn reports_finished_files_but_not_cancelled_ones() {
        let size = |name: &str| match name {
            "a.iso" | "b.zip" | "c.exe" => Some(500),
            "placeholder.zip" => Some(0),
            _ => None,
        };
        let find = |partial, added: &[String]| finished_file(partial, 400, added, size);
        assert_eq!(find("a.iso.crdownload", &[]).as_deref(), Some("a.iso"));
        assert_eq!(find("b.Ab12Cd34.zip.part", &[]).as_deref(), Some("b.zip"));
        assert_eq!(find("cancelled.zip.crdownload", &[]), None);
        assert_eq!(find("placeholder.Ab12Cd34.zip.part", &[]), None);
        let added = ["c.exe".to_string()];
        assert_eq!(
            find("Unconfirmed 9.crdownload", &added).as_deref(),
            Some("c.exe")
        );
    }

    #[test]
    fn amounts_stay_short() {
        for (bytes, text) in [
            (512, "512 B"),
            (3_250_586, "3.1 MB"),
            (44_040_192, "42 MB"),
            (1_331_439_862, "1.24 GB"),
        ] {
            assert_eq!(amount(bytes), text);
        }
    }
}
