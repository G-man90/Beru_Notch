# BERU

BERU is a Windows 11 desktop notch. Click the glow at the top center of the primary display to open it. The glow stays visible with playback paused or stopped, subject to the fullscreen setting. Hovering at the top edge opens the mini panel.

## Run

Install Node.js 22.12 or newer, stable Rust with the Windows MSVC toolchain, and Microsoft C++ Build Tools with a Windows SDK. BERU uses the Microsoft Edge WebView2 Runtime. [Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/)

```powershell
npm ci
npm run tauri -- dev
```

Look for the BERU icon in the notification area. If PowerShell cannot find Cargo, add `%USERPROFILE%\.cargo\bin` to its PATH. Choose a view from the top toolbar. The notch adjusts its height to the selected view. Click outside or press **Esc** to collapse it. The pin holds it open until you unpin it or use **X**. **Ctrl+Alt+B** opens BERU. **Ctrl+Alt+P** opens or closes it. The tray menu also opens BERU and Settings, and can quit BERU. Open **Calculator** from the toolbar or Quick Actions. Type an expression or use the keypad, then press **Enter** to calculate.

## Build and check

```powershell
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri -- build
```

The NSIS installer is generated under `src-tauri/target/release/bundle/nsis`. Release builds enable LTO and strip symbols. Debug builds show BERU process CPU and memory in System. Run `npm run dev` to preview the frontend at `http://127.0.0.1:1420`. Add `?view=mini` or `?view=settings` for those views. Windows features require the desktop process.

## Windows integrations

- BERU gets media metadata and controls from the current Windows GSMTC session. The source app determines whether actions such as skipping and seeking are available. Album art is downscaled to at most 256 px per side.
- The native Direct2D overlay draws one slim bar when playback pauses or stops. Click the glow or the three-second track pill to open BERU. WASAPI loopback feeds the reactive glow while a session plays. Audio samples stay in the capture buffer. Windows manages the secure lock screen and its media controls.
- The header shows battery percentage and charging status when Windows reports a battery. The dashboard uses a shallow panel with internal scrolling.
- **Sound & display** provides the master volume and display brightness controls. BERU handles the volume and mute keys when the Windows audio endpoint is available. **Ctrl+Alt+Page Up** and **Ctrl+Alt+Page Down** adjust supported display brightness. For changes that go through Windows, BERU shows its level indicator after it identifies and hides the matching system flyout. The volume and brightness indicators also appear over borderless fullscreen apps. At 0% or 100% brightness, where a key press changes nothing, BERU replaces any compact Windows flyout with its brightness indicator. Hardware that uses a different flyout can continue to show its Windows indicator. [Windows brightness control](https://learn.microsoft.com/windows/win32/wmicoreprov/wmimonitorbrightnessmethods)
- The mixer lists WASAPI sessions on the default multimedia output. The output switcher sets the console and multimedia defaults through the Windows audio policy COM interface. Windows keeps the separate communications default. [Core Audio session events](https://learn.microsoft.com/windows/win32/coreaudio/audio-session-events)
- CPU, memory, GPU, and network samples run every second while the panel is visible. GPU usage comes from NVIDIA NVML when available or Windows GPU Engine counters on other adapters.
- **Wi-Fi** shows connection status, switches the radio on or off, scans for nearby networks, and connects to saved networks. Choose **Windows settings** to join a new network. Windows 11 can require Location access to scan or list networks.
- **Do Not Disturb** in Quick actions opens Windows notification settings, where you can turn it on or off.
- Bluetooth uses Windows device events for paired devices and shows battery levels when Windows or the device reports them. BERU can request or release its own Bluetooth LE GATT connections. Manage classic devices and connections owned by Windows from the module's **Windows settings** button. Other clients can keep an LE device connected after BERU releases it. [Windows GATT client behavior](https://learn.microsoft.com/windows/apps/develop/devices-sensors/gatt-client)
- Clipboard history keeps up to 20 local entries and stores image thumbnails and restorable images on disk. **Clear unpinned** preserves pins. Uncheck Clipboard in Settings to stop recording changes.
- The focus timer uses a deadline, so it keeps time when BERU collapses. When a phase ends, BERU plays the Windows notification sound, shows an alert in the notch for five seconds, and prepares the next phase for you to start. The alert stays hidden over fullscreen apps when **Hide over fullscreen apps** is on; the sound still plays.

## Configuration and source

The sidebar in Settings separates Notch, Appearance, Audio glow, and Modules. Changes are previewed and saved as you make them. The live settings window saves `%APPDATA%\com.felix.notch\settings.json`. Clipboard history is stored under `%LOCALAPPDATA%\com.felix.notch\clipboard`. Change themes and module order in Settings.

`src-tauri/src` owns the Windows hooks, media, overlay, audio, stats, Bluetooth, clipboard, and focus timer. `src/ipc.ts` is the typed frontend interface. The React views live in `src/features`, `src/ui`, and `src/theme`. BERU loads the notch window at startup and keeps it hidden between uses.

