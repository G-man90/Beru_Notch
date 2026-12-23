use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
    thread,
};
use tauri::{AppHandle, Emitter};
use windows::{
    core::{Error, IInspectable, Interface, Result as WinResult, GUID, HRESULT, HSTRING},
    Devices::{
        Bluetooth::{
            BluetoothCacheMode, BluetoothDevice, BluetoothLEDevice,
            GenericAttributeProfile::GattSession,
        },
        Enumeration::{
            DeviceInformation, DeviceInformationKind, DeviceInformationUpdate, DeviceWatcher,
        },
    },
    Foundation::{
        Collections::{IIterable, IMapView},
        EventRegistrationToken, IPropertyValue, TypedEventHandler,
    },
    Storage::Streams::DataReader,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};

const CONNECTED: &str = "System.Devices.Aep.IsConnected";
const NAME: &str = "System.ItemNameDisplay";
const BATTERY: [&str; 2] = [
    "System.Devices.BatteryLife",
    "System.Devices.Aep.Battery.Level",
];

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    id: String,
    name: String,
    connected: bool,
    battery: Option<u8>,
    low_energy: bool,
    held: bool,
}

#[derive(Default)]
struct Update {
    id: String,
    name: Option<String>,
    connected: Option<bool>,
    battery: Option<u8>,
    new_device: Option<bool>,
}

enum Event {
    Show(bool),
    Update(u64, Update),
    Remove(u64, String),
    Battery(String, u8),
    Set(String, bool, Sender<Result<(), String>>),
}

pub struct Bluetooth {
    queue: Sender<Event>,
    devices: Arc<Mutex<Vec<Device>>>,
}

impl Bluetooth {
    pub fn start(app: AppHandle) -> std::io::Result<Self> {
        let (queue, events) = mpsc::channel();
        let devices = Arc::new(Mutex::new(Vec::new()));
        let output = devices.clone();
        let sender = queue.clone();
        thread::Builder::new()
            .name("beru-bluetooth".into())
            .spawn(move || {
                if let Err(error) = run(app, events, sender, output) {
                    eprintln!("BERU Bluetooth: {error}");
                }
            })?;
        Ok(Self { queue, devices })
    }

    pub fn show(&self, visible: bool) {
        let _ = self.queue.send(Event::Show(visible));
    }

    pub fn get(&self) -> Vec<Device> {
        self.devices.lock().unwrap().clone()
    }

    pub fn set(&self, id: String, connect: bool) -> Result<(), String> {
        let (reply, result) = mpsc::channel();
        self.queue
            .send(Event::Set(id, connect, reply))
            .map_err(|_| "Bluetooth service is unavailable")?;
        result
            .recv()
            .map_err(|_| "Bluetooth service is unavailable")?
    }
}

fn run(
    app: AppHandle,
    events: Receiver<Event>,
    queue: Sender<Event>,
    output: Arc<Mutex<Vec<Device>>>,
) -> WinResult<()> {
    let _apartment = Apartment::new()?;
    let mut devices: HashMap<String, Device> = HashMap::new();
    let mut held: HashMap<String, (BluetoothLEDevice, GattSession)> = HashMap::new();
    let mut batteries = HashMap::new();
    let mut watchers = Vec::new();
    let mut visible = false;
    let mut generation = 0;
    for event in events {
        match event {
            Event::Show(next) => {
                if visible == next {
                    continue;
                }
                visible = next;
                generation += 1;
                watchers.clear();
                devices.clear();
                if visible {
                    for low_energy in [true, false] {
                        if let Ok(watcher) = Watcher::new(&queue, generation, low_energy) {
                            watchers.push(watcher);
                        }
                    }
                }
            }
            Event::Update(epoch, patch) if epoch == generation => {
                if let Some(low_energy) = patch.new_device {
                    devices.entry(patch.id.clone()).or_insert_with(|| Device {
                        id: patch.id.clone(),
                        name: "Bluetooth device".into(),
                        connected: false,
                        battery: batteries.get(&patch.id).copied(),
                        low_energy,
                        held: held.contains_key(&patch.id),
                    });
                }
                if let Some(device) = devices.get_mut(&patch.id) {
                    if let Some(name) = patch.name.filter(|name| !name.is_empty()) {
                        device.name = name;
                    }
                    if let Some(connected) = patch.connected {
                        device.connected = connected;
                    }
                    if patch.battery.is_some() {
                        device.battery = patch.battery;
                    }
                }
            }
            Event::Remove(epoch, id) if epoch == generation => {
                devices.remove(&id);
            }
            Event::Battery(id, battery) if held.contains_key(&id) => {
                batteries.insert(id.clone(), battery);
                if let Some(device) = devices.get_mut(&id) {
                    device.battery = Some(battery);
                }
            }
            Event::Set(id, connect, reply) => {
                let result = if connect {
                    match devices.get_mut(&id).filter(|device| device.low_energy) {
                        Some(device) => connect_le(&id)
                            .map(|(adapter, session)| {
                                device.held = true;
                                fetch_battery(queue.clone(), id.clone(), adapter.clone());
                                held.insert(id.clone(), (adapter, session));
                            })
                            .map_err(|error| error.to_string()),
                        None => Err("Use Windows Bluetooth settings for this device".into()),
                    }
                } else if let Some((adapter, session)) = held.remove(&id) {
                    let result = session
                        .SetMaintainConnection(false)
                        .and_then(|_| session.Close());
                    let _ = adapter.Close();
                    if let Some(device) = devices.get_mut(&id) {
                        device.held = false;
                    }
                    batteries.remove(&id);
                    result.map_err(|error| error.to_string())
                } else {
                    Err("This Bluetooth connection is managed by Windows".into())
                };
                let _ = reply.send(result);
            }
            _ => continue,
        }
        let mut snapshot: Vec<_> = devices.values().cloned().collect();
        snapshot.sort_by(|a, b| {
            b.connected
                .cmp(&a.connected)
                .then(a.name.cmp(&b.name))
                .then(a.id.cmp(&b.id))
        });
        *output.lock().unwrap() = snapshot.clone();
        if visible {
            let _ = app.emit("bluetooth", snapshot);
        }
    }
    Ok(())
}

struct Watcher {
    watcher: DeviceWatcher,
    added: EventRegistrationToken,
    updated: EventRegistrationToken,
    removed: EventRegistrationToken,
}

impl Watcher {
    fn new(queue: &Sender<Event>, generation: u64, low_energy: bool) -> WinResult<Self> {
        let selector = if low_energy {
            BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)?
        } else {
            BluetoothDevice::GetDeviceSelectorFromPairingState(true)?
        };
        let properties = IIterable::<HSTRING>::try_from(
            [CONNECTED, NAME, BATTERY[0], BATTERY[1]]
                .map(HSTRING::from)
                .to_vec(),
        )?;
        let watcher = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(
            &selector,
            &properties,
            DeviceInformationKind::AssociationEndpoint,
        )?;
        let sender = queue.clone();
        let added = watcher.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(
            move |_, info| {
                if let Some(info) = info {
                    let mut update = properties_update(info.Id()?, info.Properties()?);
                    update.new_device = Some(low_energy);
                    update.name = info
                        .Name()
                        .ok()
                        .map(|name| name.to_string_lossy())
                        .or(update.name);
                    let _ = sender.send(Event::Update(generation, update));
                }
                Ok(())
            },
        ))?;
        let sender = queue.clone();
        let updated = watcher.Updated(&TypedEventHandler::<
            DeviceWatcher,
            DeviceInformationUpdate,
        >::new(move |_, info| {
            if let Some(info) = info {
                let update = properties_update(info.Id()?, info.Properties()?);
                let _ = sender.send(Event::Update(generation, update));
            }
            Ok(())
        }))?;
        let sender = queue.clone();
        let removed = watcher.Removed(&TypedEventHandler::<
            DeviceWatcher,
            DeviceInformationUpdate,
        >::new(move |_, info| {
            if let Some(info) = info {
                let _ = sender.send(Event::Remove(generation, info.Id()?.to_string_lossy()));
            }
            Ok(())
        }))?;
        let item = Self {
            watcher,
            added,
            updated,
            removed,
        };
        item.watcher.Start()?;
        Ok(item)
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.watcher.RemoveAdded(self.added);
        let _ = self.watcher.RemoveUpdated(self.updated);
        let _ = self.watcher.RemoveRemoved(self.removed);
        let _ = self.watcher.Stop();
    }
}

fn properties_update(id: HSTRING, properties: IMapView<HSTRING, IInspectable>) -> Update {
    let get = |name| {
        properties
            .Lookup(&HSTRING::from(name))
            .ok()?
            .cast::<IPropertyValue>()
            .ok()
    };
    let connected = get(CONNECTED).and_then(|value| value.GetBoolean().ok());
    let name = get(NAME)
        .and_then(|value| value.GetString().ok())
        .map(|name| name.to_string_lossy());
    let battery = BATTERY.into_iter().find_map(|key| {
        let value = get(key)?;
        value
            .GetUInt8()
            .ok()
            .or_else(|| {
                value
                    .GetUInt32()
                    .ok()
                    .and_then(|value| u8::try_from(value).ok())
            })
            .filter(|&level| level <= 100)
    });
    Update {
        id: id.to_string_lossy(),
        name,
        connected,
        battery,
        new_device: None,
    }
}

fn connect_le(id: &str) -> WinResult<(BluetoothLEDevice, GattSession)> {
    let device = BluetoothLEDevice::FromIdAsync(&HSTRING::from(id))?.get()?;
    let session = GattSession::FromDeviceIdAsync(&device.BluetoothDeviceId()?)?.get()?;
    if !session.CanMaintainConnection()? {
        return Err(Error::new(
            HRESULT(0x80004001u32 as i32),
            "This device does not allow a maintained Bluetooth LE connection",
        ));
    }
    session.SetMaintainConnection(true)?;
    Ok((device, session))
}

fn fetch_battery(queue: Sender<Event>, id: String, device: BluetoothLEDevice) {
    let _ = thread::Builder::new()
        .name("beru-bluetooth-battery".into())
        .spawn(move || {
            let Ok(_apartment) = Apartment::new() else {
                return;
            };
            if let Ok(level) = gatt_battery(&device) {
                if level <= 100 {
                    let _ = queue.send(Event::Battery(id, level));
                }
            }
        });
}

fn gatt_battery(device: &BluetoothLEDevice) -> WinResult<u8> {
    const BATTERY_SERVICE: GUID = GUID::from_u128(0x0000180f_0000_1000_8000_00805f9b34fb);
    const LEVEL: GUID = GUID::from_u128(0x00002a19_0000_1000_8000_00805f9b34fb);
    let services = device
        .GetGattServicesForUuidWithCacheModeAsync(BATTERY_SERVICE, BluetoothCacheMode::Cached)?
        .get()?;
    let service = services.Services()?.GetAt(0)?;
    let characteristics = service.GetCharacteristicsForUuidAsync(LEVEL)?.get()?;
    let value = characteristics
        .Characteristics()?
        .GetAt(0)?
        .ReadValueAsync()?
        .get()?;
    let reader = DataReader::FromBuffer(&value.Value()?)?;
    reader.ReadByte()
}

struct Apartment;

impl Apartment {
    fn new() -> WinResult<Self> {
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED)?;
        }
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            RoUninitialize();
        }
    }
}
