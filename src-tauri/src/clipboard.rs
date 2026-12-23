use crate::art::{self, Art};
use arboard::{Clipboard as SystemClipboard, ImageData};
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    collections::hash_map::DefaultHasher,
    fs,
    hash::{Hash, Hasher},
    path::PathBuf,
    sync::{
        mpsc::{self, SyncSender},
        Arc, Mutex, OnceLock,
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager};
use windows::{
    core::w,
    Win32::{
        Foundation::HWND,
        System::DataExchange::{
            AddClipboardFormatListener, IsClipboardFormatAvailable, RegisterClipboardFormatW,
        },
    },
};

const LIMIT: usize = 20;
const MAX_TEXT: usize = 256 * 1024;
const MAX_PIXELS: usize = 8 * 1024 * 1024;
static NOTIFY: OnceLock<SyncSender<()>> = OnceLock::new();

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    id: String,
    text: Option<String>,
    pinned: bool,
    #[serde(default)]
    hash: u64,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Copy { id: String },
    Pin { id: String },
    Clear,
}

pub struct Clipboard {
    store: Arc<Mutex<Store>>,
}

impl Clipboard {
    pub fn start(app: AppHandle, window: usize, directory: PathBuf) -> std::io::Result<Self> {
        let store = Arc::new(Mutex::new(Store::load(directory)));
        let worker_store = store.clone();
        let (notice, events) = mpsc::sync_channel(1);
        let _ = NOTIFY.set(notice);
        let hwnd = HWND(window as _);
        if let Err(error) = unsafe { AddClipboardFormatListener(hwnd) } {
            eprintln!("BERU clipboard listener: {error}");
        }
        thread::Builder::new()
            .name("beru-clipboard".into())
            .spawn(move || {
                let exclude = unsafe {
                    RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"))
                };
                while events.recv().is_ok() {
                    if !app
                        .state::<crate::settings::Settings>()
                        .enabled(crate::settings::Module::Clipboard)
                    {
                        continue;
                    }
                    if exclude != 0 && unsafe { IsClipboardFormatAvailable(exclude) }.is_ok() {
                        continue;
                    }
                    let Some(content) = read_clipboard() else {
                        continue;
                    };
                    let mut store = worker_store.lock().unwrap();
                    if let Err(error) = store.add(content) {
                        eprintln!("BERU clipboard: {error}");
                    }
                    if app.state::<crate::desktop::Shell>().panel_open() {
                        let _ = app.emit("clipboard", &store.items);
                    }
                }
            })?;
        Ok(Self { store })
    }

    pub fn list(&self) -> Vec<Entry> {
        self.store.lock().unwrap().items.clone()
    }

    pub fn thumbnail(&self, id: &str) -> Result<String, String> {
        let store = self.store.lock().unwrap();
        if !store
            .items
            .iter()
            .any(|entry| entry.id == id && entry.text.is_none())
        {
            return Err("Clipboard image is unavailable".into());
        }
        fs::read(store.path(id, "bmp"))
            .map(|bytes| art::data_uri("image/bmp", &bytes))
            .map_err(|error| error.to_string())
    }

    pub fn apply(&self, action: Action) -> Result<Vec<Entry>, String> {
        let mut store = self.store.lock().unwrap();
        match action {
            Action::Copy { id } => {
                let entry = store
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .ok_or("Clipboard item is unavailable")?;
                let mut clipboard = SystemClipboard::new().map_err(|error| error.to_string())?;
                if let Some(text) = &entry.text {
                    clipboard
                        .set_text(text.clone())
                        .map_err(|error| error.to_string())?;
                } else {
                    let bytes =
                        fs::read(store.path(&id, "rgba")).map_err(|error| error.to_string())?;
                    let image = decode_image(&bytes).ok_or("Clipboard image is invalid")?;
                    clipboard
                        .set_image(image)
                        .map_err(|error| error.to_string())?;
                }
            }
            Action::Pin { id } => {
                let mut next = store.items.clone();
                let entry = next
                    .iter_mut()
                    .find(|item| item.id == id)
                    .ok_or("Clipboard item is unavailable")?;
                entry.pinned = !entry.pinned;
                store.commit(next).map_err(|error| error.to_string())?;
            }
            Action::Clear => {
                let next = store
                    .items
                    .iter()
                    .filter(|item| item.pinned)
                    .cloned()
                    .collect();
                store.commit(next).map_err(|error| error.to_string())?;
            }
        }
        Ok(store.items.clone())
    }
}

pub fn notify() {
    if let Some(queue) = NOTIFY.get() {
        let _ = queue.try_send(());
    }
}

enum Content {
    Text(String),
    Image(ImageData<'static>),
}

fn read_clipboard() -> Option<Content> {
    let mut clipboard = SystemClipboard::new().ok()?;
    for attempt in 0..3 {
        match clipboard.get_text() {
            Ok(text) if !text.is_empty() && text.len() <= MAX_TEXT => {
                return Some(Content::Text(text))
            }
            Ok(_) => return None,
            Err(arboard::Error::ClipboardOccupied) if attempt < 2 => {
                thread::sleep(Duration::from_millis(30));
                continue;
            }
            Err(_) => {}
        }
        if let Ok(image) = clipboard.get_image() {
            if image
                .width
                .checked_mul(image.height)
                .is_some_and(|pixels| pixels > 0 && pixels <= MAX_PIXELS)
            {
                return Some(Content::Image(image));
            }
        }
        break;
    }
    None
}

struct Store {
    directory: PathBuf,
    items: Vec<Entry>,
}

impl Store {
    fn load(directory: PathBuf) -> Self {
        let mut items: Vec<Entry> = fs::read(directory.join("history.json"))
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        items.retain(|entry| {
            !entry.id.is_empty() && entry.id.bytes().all(|byte| byte.is_ascii_digit())
        });
        items.truncate(LIMIT);
        Self { directory, items }
    }

    fn path(&self, id: &str, extension: &str) -> PathBuf {
        self.directory.join(format!("{id}.{extension}"))
    }

    fn add(&mut self, content: Content) -> std::io::Result<()> {
        let mut hash = DefaultHasher::new();
        match &content {
            Content::Text(text) => {
                0u8.hash(&mut hash);
                text.hash(&mut hash);
            }
            Content::Image(image) => {
                1u8.hash(&mut hash);
                image.width.hash(&mut hash);
                image.height.hash(&mut hash);
                image.bytes.hash(&mut hash);
            }
        }
        let hash = hash.finish();
        let mut next = self.items.clone();
        if let Some(index) = next.iter().position(|entry| entry.hash == hash) {
            if index == 0 {
                return Ok(());
            }
            let entry = next.remove(index);
            next.insert(0, entry);
            return self.commit(next);
        }
        if next.len() >= LIMIT {
            let Some(index) = next.iter().rposition(|entry| !entry.pinned) else {
                return Ok(());
            };
            next.remove(index);
        }
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
            .to_string();
        let text = match content {
            Content::Text(text) => Some(text),
            Content::Image(image) => {
                fs::create_dir_all(&self.directory)?;
                self.write_image(&id, &image)?;
                None
            }
        };
        next.insert(
            0,
            Entry {
                id: id.clone(),
                text,
                pinned: false,
                hash,
            },
        );
        let result = self.commit(next);
        if result.is_err() {
            self.remove_image(&id);
        }
        result
    }

    fn commit(&mut self, next: Vec<Entry>) -> std::io::Result<()> {
        fs::create_dir_all(&self.directory)?;
        let data = serde_json::to_vec(&next)?;
        let temporary = self.directory.join("history.tmp");
        fs::write(&temporary, data)?;
        fs::rename(temporary, self.directory.join("history.json"))?;
        for old in &self.items {
            if old.text.is_none() && !next.iter().any(|entry| entry.id == old.id) {
                self.remove_image(&old.id);
            }
        }
        self.items = next;
        Ok(())
    }

    fn write_image(&self, id: &str, image: &ImageData<'_>) -> std::io::Result<()> {
        use std::io::Write;
        let write = || {
            let mut full = fs::File::create(self.path(id, "rgba"))?;
            full.write_all(&(image.width as u32).to_le_bytes())?;
            full.write_all(&(image.height as u32).to_le_bytes())?;
            full.write_all(&image.bytes)?;
            fs::write(self.path(id, "bmp"), thumbnail(image))
        };
        let result = write();
        if result.is_err() {
            self.remove_image(id);
        }
        result
    }

    fn remove_image(&self, id: &str) {
        for extension in ["bmp", "rgba"] {
            let _ = fs::remove_file(self.path(id, extension));
        }
    }
}

fn decode_image(bytes: &[u8]) -> Option<ImageData<'_>> {
    let width = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
    let height = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?) as usize;
    let expected = width.checked_mul(height)?.checked_mul(4)?;
    let pixels = bytes.get(8..)?;
    if pixels.len() != expected || expected == 0 {
        return None;
    }
    Some(ImageData {
        width,
        height,
        bytes: Cow::Borrowed(pixels),
    })
}

fn thumbnail(image: &ImageData<'_>) -> Vec<u8> {
    let scale = (112.0 / image.width.max(image.height) as f64).min(1.0);
    let width = ((image.width as f64 * scale).round() as usize).max(1);
    let height = ((image.height as f64 * scale).round() as usize).max(1);
    let mut bgra = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let i = (y * image.height / height * image.width + x * image.width / width) * 4;
            bgra.extend_from_slice(&[
                image.bytes[i + 2],
                image.bytes[i + 1],
                image.bytes[i],
                image.bytes[i + 3],
            ]);
        }
    }
    Art {
        width: width as u32,
        height: height as u32,
        bgra,
        dominant: [0.0; 3],
    }
    .bitmap()
}
