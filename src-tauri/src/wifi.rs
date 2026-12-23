use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    ffi::c_void,
    mem::size_of,
    ptr,
    sync::{mpsc, Mutex},
    time::{Duration, Instant},
};
use windows::{
    core::{GUID, PCWSTR},
    Win32::{
        Foundation::{ERROR_ACCESS_DENIED, HANDLE, WIN32_ERROR},
        NetworkManagement::WiFi::*,
    },
};

static OPERATIONS: Mutex<()> = Mutex::new(());

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    Status,
    Power { enabled: bool },
    Scan,
    Connect { profile: String },
    Disconnect,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Radio {
    Unavailable,
    Unknown,
    Blocked,
    Off,
    On,
}

#[derive(Serialize)]
pub struct Snapshot {
    radio: Radio,
    connected: bool,
    ssid: Option<String>,
    networks: Option<Vec<Network>>,
}

#[derive(Serialize)]
struct Network {
    name: String,
    profile: Option<String>,
    secured: bool,
    signal: u32,
    connected: bool,
}

pub fn apply(request: Request) -> Result<Snapshot, String> {
    let _operation = OPERATIONS
        .lock()
        .map_err(|_| "Wi-Fi controls are unavailable")?;
    let mut client = Client::open()?;
    let Some(interface) = client.interface()? else {
        return Ok(Snapshot {
            radio: Radio::Unavailable,
            connected: false,
            ssid: None,
            networks: None,
        });
    };
    let id = interface.InterfaceGuid;
    let networks = match request {
        Request::Status => None,
        Request::Power { enabled } => {
            let desired = if enabled {
                dot11_radio_state_on
            } else {
                dot11_radio_state_off
            };
            for mut phy in client.radios(&id)? {
                if phy.dot11SoftwareRadioState != desired {
                    phy.dot11SoftwareRadioState = desired;
                    check(
                        unsafe {
                            WlanSetInterface(
                                client.handle,
                                &id,
                                wlan_intf_opcode_radio_state,
                                size_of::<WLAN_PHY_RADIO_STATE>() as u32,
                                ptr::from_ref(&phy).cast(),
                                None,
                            )
                        },
                        "Change Wi-Fi power",
                    )?;
                }
            }
            None
        }
        Request::Scan => {
            let events = client.listen()?;
            check(
                unsafe { WlanScan(client.handle, &id, None, None, None) },
                "Scan for Wi-Fi",
            )?;
            if wait(
                &events,
                id,
                Duration::from_secs(5),
                &[
                    wlan_notification_acm_scan_complete,
                    wlan_notification_acm_scan_fail,
                ],
            ) == Some(wlan_notification_acm_scan_fail)
            {
                return Err("Windows could not scan for Wi-Fi networks.".into());
            }
            Some(client.networks(&id)?)
        }
        Request::Connect { profile } => {
            let networks = client.networks(&id)?;
            let Some(network) = networks
                .iter()
                .find(|item| item.profile.as_deref() == Some(&profile))
            else {
                return Err("That saved network is no longer available. Scan again.".into());
            };
            if !network.connected {
                let events = client.listen()?;
                let profile_name: Vec<u16> = profile.encode_utf16().chain([0]).collect();
                let parameters = WLAN_CONNECTION_PARAMETERS {
                    wlanConnectionMode: wlan_connection_mode_profile,
                    strProfile: PCWSTR(profile_name.as_ptr()),
                    dot11BssType: dot11_BSS_type_infrastructure,
                    ..Default::default()
                };
                check(
                    unsafe { WlanConnect(client.handle, &id, &parameters, None) },
                    "Connect to Wi-Fi",
                )?;
                wait(
                    &events,
                    id,
                    Duration::from_secs(18),
                    &[wlan_notification_acm_connection_complete],
                );
            }
            let networks = client.networks(&id)?;
            if !networks
                .iter()
                .any(|item| item.connected && item.profile.as_deref() == Some(&profile))
            {
                return Err(
                    "Windows did not connect to that network. Check it in Wi-Fi settings.".into(),
                );
            }
            Some(networks)
        }
        Request::Disconnect => {
            if interface.isState == wlan_interface_state_connected {
                let events = client.listen()?;
                check(
                    unsafe { WlanDisconnect(client.handle, &id, None) },
                    "Disconnect Wi-Fi",
                )?;
                wait(
                    &events,
                    id,
                    Duration::from_secs(5),
                    &[wlan_notification_acm_disconnected],
                );
            }
            None
        }
    };
    let radio = client
        .radios(&id)
        .map(|phys| radio_state(&phys))
        .unwrap_or(Radio::Unknown);
    let connected = client
        .interface()?
        .is_some_and(|item| item.isState == wlan_interface_state_connected);
    let ssid = connected.then(|| client.connected_ssid(&id)).flatten();
    Ok(Snapshot {
        radio,
        connected,
        ssid,
        networks,
    })
}

fn radio_state(phys: &[WLAN_PHY_RADIO_STATE]) -> Radio {
    if phys.iter().any(|phy| {
        phy.dot11SoftwareRadioState == dot11_radio_state_on
            && phy.dot11HardwareRadioState == dot11_radio_state_on
    }) {
        Radio::On
    } else if !phys.is_empty()
        && phys
            .iter()
            .all(|phy| phy.dot11HardwareRadioState == dot11_radio_state_off)
    {
        Radio::Blocked
    } else if !phys.is_empty()
        && phys.iter().all(|phy| {
            phy.dot11SoftwareRadioState == dot11_radio_state_off
                || phy.dot11HardwareRadioState == dot11_radio_state_off
        })
    {
        Radio::Off
    } else {
        Radio::Unknown
    }
}

type Notice = (GUID, WLAN_NOTIFICATION_ACM);

struct Client {
    handle: HANDLE,
    notifications: Option<Box<mpsc::SyncSender<Notice>>>,
}

impl Client {
    fn open() -> Result<Self, String> {
        let mut handle = HANDLE::default();
        let mut version = 0;
        check(
            unsafe { WlanOpenHandle(2, None, &mut version, &mut handle) },
            "Open the Windows Wi-Fi service",
        )?;
        Ok(Self {
            handle,
            notifications: None,
        })
    }

    fn interface(&self) -> Result<Option<WLAN_INTERFACE_INFO>, String> {
        let mut result = ptr::null_mut();
        check(
            unsafe { WlanEnumInterfaces(self.handle, None, &mut result) },
            "Read Wi-Fi adapters",
        )?;
        let list = Buffer(result);
        // The first entry begins the variable-length array returned by Windows.
        if list.0.is_null() || unsafe { ptr::addr_of!((*list.0).dwNumberOfItems).read() } == 0 {
            return Ok(None);
        }
        Ok(Some(unsafe {
            ptr::addr_of!((*list.0).InterfaceInfo)
                .cast::<WLAN_INTERFACE_INFO>()
                .read()
        }))
    }

    fn radios(&self, id: &GUID) -> Result<Vec<WLAN_PHY_RADIO_STATE>, String> {
        let mut size = 0;
        let mut result = ptr::null_mut();
        check(
            unsafe {
                WlanQueryInterface(
                    self.handle,
                    id,
                    wlan_intf_opcode_radio_state,
                    None,
                    &mut size,
                    &mut result,
                    None,
                )
            },
            "Read Wi-Fi power",
        )?;
        let data = Buffer(result);
        if data.0.is_null() || (size as usize) < size_of::<u32>() {
            return Err("Windows returned an incomplete Wi-Fi power status.".into());
        }
        let radio = data.0.cast::<WLAN_RADIO_STATE>();
        let count = unsafe { ptr::addr_of!((*radio).dwNumberOfPhys).read() } as usize;
        let offset = std::mem::offset_of!(WLAN_RADIO_STATE, PhyRadioState);
        if count > WLAN_MAX_PHY_INDEX as usize
            || (size as usize) < offset + count * size_of::<WLAN_PHY_RADIO_STATE>()
        {
            return Err("Windows returned an incomplete Wi-Fi power status.".into());
        }
        let entries =
            unsafe { ptr::addr_of!((*radio).PhyRadioState).cast::<WLAN_PHY_RADIO_STATE>() };
        Ok(unsafe { std::slice::from_raw_parts(entries, count) }.to_vec())
    }

    fn connected_ssid(&self, id: &GUID) -> Option<String> {
        let mut size = 0;
        let mut result = ptr::null_mut();
        let status = unsafe {
            WlanQueryInterface(
                self.handle,
                id,
                wlan_intf_opcode_current_connection,
                None,
                &mut size,
                &mut result,
                None,
            )
        };
        let data = Buffer(result);
        if status != 0
            || data.0.is_null()
            || (size as usize) < size_of::<WLAN_CONNECTION_ATTRIBUTES>()
        {
            return None;
        }
        let attributes = unsafe { &*data.0.cast::<WLAN_CONNECTION_ATTRIBUTES>() };
        let ssid = &attributes.wlanAssociationAttributes.dot11Ssid;
        let name = ssid.ucSSID.get(..ssid.uSSIDLength as usize)?;
        (!name.is_empty()).then(|| String::from_utf8_lossy(name).into_owned())
    }

    fn networks(&self, id: &GUID) -> Result<Vec<Network>, String> {
        let mut result = ptr::null_mut();
        check(
            unsafe { WlanGetAvailableNetworkList(self.handle, id, 0, None, &mut result) },
            "List Wi-Fi networks",
        )?;
        let list = Buffer(result);
        if list.0.is_null() {
            return Ok(Vec::new());
        }
        let count = unsafe { ptr::addr_of!((*list.0).dwNumberOfItems).read() } as usize;
        if count == 0 {
            return Ok(Vec::new());
        }
        if count > isize::MAX as usize / size_of::<WLAN_AVAILABLE_NETWORK>() {
            return Err("Windows returned an invalid Wi-Fi network list.".into());
        }
        // Use the allocation's base pointer, not a reference to the one-element field.
        let entries = unsafe {
            std::slice::from_raw_parts(
                ptr::addr_of!((*list.0).Network).cast::<WLAN_AVAILABLE_NETWORK>(),
                count,
            )
        };
        let mut networks: Vec<_> = entries
            .iter()
            .filter_map(|entry| {
                let ssid = entry
                    .dot11Ssid
                    .ucSSID
                    .get(..entry.dot11Ssid.uSSIDLength as usize)?;
                if ssid.is_empty() || entry.dot11BssType != dot11_BSS_type_infrastructure {
                    return None;
                }
                let profile = (entry.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0)
                    .then(|| wide(&entry.strProfileName))
                    .filter(|name| !name.is_empty());
                Some((
                    ssid,
                    Network {
                        name: String::from_utf8_lossy(ssid).into_owned(),
                        profile,
                        secured: entry.bSecurityEnabled.as_bool(),
                        signal: entry.wlanSignalQuality.min(100),
                        connected: entry.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                    },
                ))
            })
            .collect();
        networks.sort_by(|(_, left), (_, right)| {
            right
                .connected
                .cmp(&left.connected)
                .then(right.profile.is_some().cmp(&left.profile.is_some()))
                .then(right.signal.cmp(&left.signal))
                .then(left.name.cmp(&right.name))
        });
        let mut seen = HashSet::new();
        Ok(networks
            .into_iter()
            .filter_map(|(ssid, item)| seen.insert((ssid, item.secured)).then_some(item))
            .collect())
    }

    fn listen(&mut self) -> Result<mpsc::Receiver<Notice>, String> {
        let (sender, receiver) = mpsc::sync_channel::<Notice>(32);
        let sender = Box::new(sender);
        check(
            unsafe {
                WlanRegisterNotification(
                    self.handle,
                    WLAN_NOTIFICATION_SOURCE_ACM,
                    false,
                    Some(on_notification),
                    Some(ptr::from_ref(sender.as_ref()).cast()),
                    None,
                    None,
                )
            },
            "Watch the Wi-Fi operation",
        )?;
        self.notifications = Some(sender);
        Ok(receiver)
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // Windows drains callbacks when it closes the handle. The context is dropped afterward.
        unsafe { WlanCloseHandle(self.handle, None) };
    }
}

struct Buffer<T>(*mut T);

impl<T> Drop for Buffer<T> {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WlanFreeMemory(self.0.cast()) };
        }
    }
}

#[allow(non_upper_case_globals)]
unsafe extern "system" fn on_notification(data: *mut L2_NOTIFICATION_DATA, context: *mut c_void) {
    if let (Some(data), Some(sender)) = (
        data.as_ref(),
        context.cast::<mpsc::SyncSender<Notice>>().as_ref(),
    ) {
        let code = WLAN_NOTIFICATION_ACM(data.NotificationCode as i32);
        if matches!(
            code,
            wlan_notification_acm_scan_complete
                | wlan_notification_acm_scan_fail
                | wlan_notification_acm_connection_complete
                | wlan_notification_acm_disconnected
        ) {
            let _ = sender.try_send((data.InterfaceGuid, code));
        }
    }
}

fn wait(
    events: &mpsc::Receiver<Notice>,
    id: GUID,
    timeout: Duration,
    codes: &[WLAN_NOTIFICATION_ACM],
) -> Option<WLAN_NOTIFICATION_ACM> {
    let deadline = Instant::now() + timeout;
    loop {
        let remaining = deadline.checked_duration_since(Instant::now())?;
        let (interface, code) = events.recv_timeout(remaining).ok()?;
        if interface == id && codes.contains(&code) {
            return Some(code);
        }
    }
}

fn wide(value: &[u16]) -> String {
    let end = value
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(value.len());
    String::from_utf16_lossy(&value[..end])
}

fn check(code: u32, action: &str) -> Result<(), String> {
    if code == 0 {
        return Ok(());
    }
    if code == ERROR_ACCESS_DENIED.0 && matches!(action, "Scan for Wi-Fi" | "List Wi-Fi networks") {
        return Err("Windows denied access to nearby networks. Check Location permissions or use Wi-Fi settings.".into());
    }
    Err(format!(
        "{action}: {}",
        windows::core::Error::from(WIN32_ERROR(code)).message()
    ))
}
