# BERU

BERU is a Windows 11 desktop notch. Click the glow at the top center of the primary display to open it. The glow stays visible with playback paused or stopped, subject to the fullscreen setting. Hovering at the top edge brings BERU out to peek; while music is playing it opens the small player instead.

## Install

1. Open the [latest release](https://github.com/G-man90/Beru_Notch/releases/latest).
2. Download the file that ends in `-setup.exe`. The source code zip does not contain the app.
3. Open the file to install BERU. The installer is not signed, so Windows may show "Windows protected your PC". Choose **More info**, then **Run anyway**.

For the DuoView controls, use the [BERU × DuoView crossover](https://github.com/G-man90/Beru_Notch/releases/tag/beru-x-duoview) instead. It replaces the regular BERU and keeps your settings.

To update, quit BERU from its tray icon, then install the newer version the same way. Your settings are kept.

## Run from source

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

To publish a version, set the same new number in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`, commit, then push a matching tag such as `v0.2.0`. GitHub Actions runs the tests, builds the installer, and adds it to the Releases page.

## Windows integrations

- BERU gets media metadata and controls from the current Windows GSMTC session. The source app determines whether actions such as skipping and seeking are available. Album art is downscaled to at most 256 px per side.
- The native Direct2D overlay draws one slim bar when playback pauses or stops. Click the glow or the three-second track pill to open BERU. WASAPI loopback feeds the reactive glow while a session plays. Audio samples stay in the capture buffer. Windows manages the secure lock screen and its media controls.
- The header shows battery percentage and charging status when Windows reports a battery. The panel names the open module, takes its color from the album cover, and scrolls inside when a list is long. The playback bar is a wave that moves with the sound; drag it to seek.
- **Sound & display** provides the master volume and display brightness controls. BERU handles the volume and mute keys when the Windows audio endpoint is available. **Ctrl+Alt+Page Up** and **Ctrl+Alt+Page Down** adjust supported display brightness. For changes that go through Windows, BERU shows its level indicator after it identifies and hides the matching system flyout. The volume and brightness indicators also appear over borderless fullscreen apps. At 0% or 100% brightness, where a key press changes nothing, BERU replaces any compact Windows flyout with its brightness indicator. Hardware that uses a different flyout can continue to show its Windows indicator. [Windows brightness control](https://learn.microsoft.com/windows/win32/wmicoreprov/wmimonitorbrightnessmethods)
- The mixer lists WASAPI sessions on the default multimedia output. The output switcher sets the console and multimedia defaults through the Windows audio policy COM interface. Windows keeps the separate communications default. [Core Audio session events](https://learn.microsoft.com/windows/win32/coreaudio/audio-session-events)
- CPU, memory, GPU, and network samples run every second while the panel is visible. GPU usage comes from NVIDIA NVML when available or Windows GPU Engine counters on other adapters.
- **Wi-Fi** shows connection status, switches the radio on or off, scans for nearby networks, and connects to saved networks. Choose **Windows settings** to join a new network. Windows 11 can require Location access to scan or list networks.
- **Do Not Disturb** in Quick actions opens Windows notification settings, where you can turn it on or off.
- Bluetooth uses Windows device events for paired devices and shows battery levels when Windows or the device reports them. BERU can request or release its own Bluetooth LE GATT connections. Manage classic devices and connections owned by Windows from the module's **Windows settings** button. Other clients can keep an LE device connected after BERU releases it. [Windows GATT client behavior](https://learn.microsoft.com/windows/apps/develop/devices-sensors/gatt-client)
- Clipboard history keeps up to 20 local entries and stores image thumbnails and restorable images on disk. **Clear unpinned** preserves pins. Uncheck Clipboard in Settings to stop recording changes.
- The quick alarm takes a time from 1 second to 23:59:59, or starts at once from a preset. The countdown shows in the closed notch. When it rings, Windows plays its alarm sound until you choose **Stop** or **Snooze 5 min** in the notch or the panel. It keeps time while the panel is closed, but not after BERU quits.
- Battery alerts appear when you plug in, and once each when the battery falls to 20% and 10%. Turn them off in **Settings > Notch**.
- The closed notch shows browser downloads that save to your Windows Downloads folder, with the amount and speed. It cannot show a percentage, because the unfinished file does not state its full size. Very short downloads can finish before BERU sees them.
- **Settings > Icon** sets the color of BERU's face: the original purple, the main color of your color mode, one or two colors that you pick, or two colors from the album cover. The tray and app icons stay purple.
- The second-screen button left of the pin starts DuoView. While DuoView waits for an iPad, the button opens the DuoView window. Once an iPad is connected, it opens controls to switch the sound, turn touch on the iPad on or off, open DuoView, or quit it. A second page shows what DuoView is using and changes the resolution, picture quality, and frame rate. Get DuoView from its [latest release](https://github.com/G-man90/DuoView/releases/latest). BERU finds an installed DuoView by itself; open any other copy once first.
- **Settings > Gestures** controls how BERU moves: blinking, watching your cursor, dancing to the music, and more. Choose how lively the gestures are, turn single ones off, or turn them all off. BERU stays still when animation effects are off in Windows.
- BERU moves back to the top center when the screen resolution or scaling changes.

## Configuration and source

The sidebar in Settings separates Notch, Appearance, Audio glow, Icon, Gestures, and Modules. Changes are previewed and saved as you make them. The live settings window saves `%APPDATA%\com.felix.notch\settings.json`. Clipboard history is stored under `%LOCALAPPDATA%\com.felix.notch\clipboard`. Change themes and module order in Settings.

`src-tauri/src` owns the Windows hooks, media, overlay, audio, stats, Bluetooth, clipboard, downloads, battery alerts, quick alarm, and the link to DuoView. `src/ipc.ts` is the typed frontend interface. The React views live in `src/features`, `src/ui`, and `src/theme`. BERU loads the notch window at startup and keeps it hidden between uses.

