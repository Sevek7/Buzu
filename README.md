# Buzu

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/buzu-showcase-still.webp">
    <img src="docs/media/buzu-showcase.webp" alt="Buzu waves and sends hearts above the Smart Taskbar as app icons lift under the pointer" width="952">
  </picture>
</p>
<p align="center">
  <strong>An animated desktop companion and a smart taskbar for Windows.</strong>
</p>
<p align="center">
  <a href="https://github.com/Sevek7/Buzu/releases/tag/v0.1.1"><strong>Download for Windows</strong></a>
  · <a href="#smart-taskbar">Smart Taskbar</a>
  · <a href="#meet-buzu">Meet Buzu</a>
  · <a href="#build-from-source">Build from source</a>
</p>

## Smart Taskbar

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/buzu-taskbar.png">
  <img src="docs/media/buzu-taskbar-demo.webp" alt="Taskbar demo with icon magnification, the modes panel, sound output selection, and a switch to the Frosted Light theme" width="952">
</picture>

Turn on **Buzu Taskbar** in **Settings → Taskbar** to replace the Windows taskbar and use Buzu’s system controls. Keep your editor and terminal in a working set, then switch to Study when you need your reader and notes. You can leave every open app within reach in both modes.

| Feature | What you can do |
| --- | --- |
| **Apps and windows** | Reorder pins, group them into folders, and place dividers where you want them. Running apps have an indicator, and the foreground app has its own highlight. Hover over a group of open windows for live previews. |
| **Motion and themes** | Icons lift and grow under the pointer. With Genie enabled, a single window can fold into its icon when minimized and unfold on restore. Choose from eight themes, including Smoked Glass, Frosted Light, and OLED Black. |
| **Placement** | Change the dock’s size and put it on the bottom, left, or right. Use one display or all connected displays. Float over apps, reserve workspace, or hide the dock when a window covers it. |
| **Modes and working sets** | Switch between Everyday, Focus, Study, and Gaming, or save your own set. **Legacy Lane** can import your existing Windows taskbar pins. |
| **Suggestions and activity** | Get app and website suggestions based on what you’re working in. Enable the local Activity report if you want to see time by app and optional Focus or Study suggestions. |
| **Sound and system controls** | Switch between headphones and speakers, open the per-app mixer, or scroll over the speaker to change volume. See nearby Wi-Fi networks, open tray app menus, and reach the Windows calendar from the clock. |
| **Recent files and file drops** | Right-click supported apps for recent files. Drop a document, image, or media file on a compatible app to open it. |

<details>
  <summary><strong>See modes and audio controls</strong></summary>
  <img src="docs/media/buzu-taskbar-controls.png" alt="The Taskbar modes panel with a custom working set beside the Sound panel with three playback devices" width="1120">
</details>

To bring back the Windows taskbar, switch off Buzu Taskbar or press <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>F11</kbd>.

## Meet Buzu

<p align="center">
  <img src="docs/media/buzu-island.gif" alt="Buzu’s startup animation and the expanded Dynamic Island with Home and Quick settings" width="680">
</p>

| Feature | What you can do |
| --- | --- |
| **Dynamic Island** | Open it by hover, click, or keyboard shortcut. See notifications, control playback, and reach Chat, Voice, and Quick settings. |
| **Floating companion** | Drag Buzu out of the Island and drop him back to dock. Choose head-only or full body, adjust his size and frame rate, and decide how he follows the pointer. Peek keeps him within reach at the screen edge. |
| **Local or cloud chat** | Pick a downloadable local model or connect a provider. Start a quick chat in the Island and find past chats in the dashboard. Set how long Buzu keeps chats. |
| **Voice messages** | Choose a downloadable speech model and assign a global shortcut. Tap once to record and again to send, or hold the shortcut to record and release to send. |
| **Media reactions** | Follow playback in the Island with track titles, controls, and a spectrum visualizer. Buzu joins in with music or cinema reactions when Windows reports the media type. |
| **Windows tools and gaming** | Enable tools such as app launching or screenshots in **Computer Tools**. Buzu can get out of the way in fullscreen games and show an optional performance overlay. Available readings depend on the system. |

### Buzu expressions

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/reactions/preview.png">
  <img src="docs/media/reactions/preview.webp" alt="Buzu’s animated head with a big grin, heart eyes, surprise, a grumpy frown, sleep, and a sneeze" width="690">
</picture>

[Big Grin](docs/media/reactions/buzu-grin.gif) · [Love](docs/media/reactions/buzu-love.gif) · [Surprised](docs/media/reactions/buzu-surprised.gif) · [Grumpy](docs/media/reactions/buzu-grumpy.gif) · [Sleepy](docs/media/reactions/buzu-sleepy.gif) · [Achoo!](docs/media/reactions/buzu-sneeze.gif)

<details>
  <summary><strong>See Buzu Studio</strong></summary>
  <p>Change outfits and colors while Buzu acts out the expression you pick.</p>
  <img src="docs/media/buzu-studio.png" alt="Buzu Studio with the live explorer outfit preview and the wardrobe" width="1120">
</details>

## Windows preview

Download [Buzu 0.1.1 for Windows](https://github.com/Sevek7/Buzu/releases/download/v0.1.1/Buzu_0.1.1_x64-setup.exe) for Windows 10 or 11 x64. The unsigned installer is about **54 MiB**, and the [release page](https://github.com/Sevek7/Buzu/releases/tag/v0.1.1) includes its SHA-256 checksum. Setup runs offline when Microsoft Edge WebView2 is already installed. Otherwise, Setup needs an internet connection to fetch it.

Pick your chat model in **Settings → AI Models** and your voice transcription model in **Speech Models**. Buzu keeps local models and settings under your Windows account and sends requests to a cloud provider when you choose one. You can turn on **Privacy Shield** in Settings.

## Build from source

Use Node.js 22.12+ or 24, Rust with the `x86_64-pc-windows-msvc` target, and Visual Studio C++ Build Tools with the Windows SDK and CMake. Ensure `cmake` is on PATH when using standalone Build Tools. The first build needs internet to fetch dependencies and the Windows frame-timing helper.

```powershell
npm ci
npm run desktop:verify
npm run desktop:installer
```

The installer and checksum are written to the `release/bundle/nsis/` folder under the build target directory. Use `npm run dev` for the character prototype in a browser.

[Release notes](CHANGELOG.md) · [Third-party notices](licenses/)
