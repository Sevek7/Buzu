# Buzu

![Animated Buzu in his explorer outfit, waving, grinning and sending hearts](docs/media/buzu-hero.gif)

Buzu is an animated Windows desktop companion. Keep him in the Dynamic Island or let him roam the desktop. Open the Island to see notifications, control media, or talk to him.

## Get Buzu

Download **`Buzu_0.1.1_x64-setup.exe`** from the **Releases** tab. This preview supports Windows 10 and 11 on x64. Setup installs for your Windows account and fetches Microsoft Edge WebView2 when needed. On a PC with WebView2 already installed, setup works offline.

The installer is about **54 MiB** and is unsigned. The release includes a `.sha256` file you can compare with the output of this command.

```powershell
Get-FileHash .\Buzu_0.1.1_x64-setup.exe -Algorithm SHA256
```

## On your desktop

![The Buzu Island startup animation followed by the Home and Quick settings panels](docs/media/buzu-island.gif)

- **Dynamic Island** opens by hover, click, or a shortcut. It surfaces recent notifications, quick controls, and media playback. Buzu can follow the pointer, float independently, or peek from the screen edge.
- **Smart Taskbar** is optional. Pin apps, switch between open windows, preview groups, and choose a mode for work, study, or gaming. Press <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>F11</kbd> to restore the Windows taskbar.
- **Chat and voice** work with downloadable local models or a cloud provider you connect. Use the Island for quick replies or the dashboard for full conversations and history. Voice input has a global shortcut with tap and hold modes.
- **Windows tools** let Buzu act on requests such as opening installed apps or taking a screenshot. You control access in **Settings → Computer Tools**.

## Make Buzu yours

![Buzu Studio with the live explorer outfit preview and the wardrobe](docs/media/buzu-studio.png)

Buzu Studio has a live preview for outfits, colors, and reactions. Change the Island and Taskbar themes, choose a display, and set how Buzu tracks your pointer. Media can trigger a music reaction or a cinema reaction when the source reports video.

## Models and privacy

Chat and speech model downloads are managed separately in **Settings → AI Models** and **Speech Models**. The first download needs internet. If you connect a cloud provider, your requests are sent to that provider. Local model files, preferences, and chat history are stored per Windows account. Privacy Shield and chat retention are configurable in Settings.

## Build from source

Use Node.js 22.12+ or 24, Rust with the `x86_64-pc-windows-msvc` target, and Visual Studio C++ Build Tools with the Windows SDK and CMake. Ensure `cmake` is on PATH when using standalone Build Tools. The first build needs internet to fetch dependencies and the pinned PresentMon helper.

```powershell
npm ci
npm run desktop:verify
npm run desktop:installer
```

The installer and checksum are written to `src-tauri/target/release/bundle/nsis/`. Use `npm run dev` for the character prototype in a browser.

## Credits

Buzu uses [Tauri](https://tauri.app/) and Vue. Local speech builds on [Handy](https://github.com/cjpais/handy). [Muelle](https://github.com/crafter-station/Muelle) informed the Taskbar's Windows integration and animation. [PresentMon](https://github.com/GameTechDev/PresentMon) provides game frame timing.

[Release notes](CHANGELOG.md) · [Third-party notices](licenses/)
