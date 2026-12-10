# Buzu privacy policy
_Last updated: 10 December 2026_

Buzu is a free, open-source desktop companion for Windows. It runs on your PC. It has no account, no analytics, no telemetry and no server of its own.

## What stays on your PC
- Settings, chats, reminders, macros, check-ins, the notification list and a short history of quick commands (24 hours).
- **Clipboard history** (on by default; up to 50 items, kept 7 days, encrypted). You can turn it off or clear it.
- **Buzu's memory** (optional, off by default, encrypted with your Windows account) and **"About You"** (empty unless you fill it in).
- **App activity history** (optional, off by default; kept 30 days).
- **Microphone audio.** It is processed on your PC and never saved. The microphone opens only while you record, dictate, test the wake word, or have "Hey Buzu" listening turned on.
- **Screen context.** When you ask Buzu something by voice, it can read the app in front, its window title, the files selected in Explorer and the text under the pointer. This stays on your PC and is used only by local models. It is off with Privacy Shield and for apps you block.
- **Windows notifications** (optional, off by default). Read to react to them; nothing is saved.
- **"Explain this" pictures.** One picture is taken only when you ask. It stays in memory for that request and is never saved.
- **API keys and MCP secrets**, stored encrypted by Windows (DPAPI and Credential Manager).
- A local error log with personal data removed, in %LOCALAPPDATA%\app.buzu.companion\logs. "Report a problem" saves a file on your PC; nothing is uploaded.

## When Buzu uses the internet
Once after installation, Buzu downloads its voice and wake-word models from GitHub. It also checks GitHub for updates (you can turn this off). Everything else happens only when you turn it on or ask:

| Feature | Goes to | What is sent |
|---|---|---|
| Voice and wake-word models | GitHub | Download requests only. |
| Update check and updates | GitHub | A request for the latest release. No personal data. |
| Weather widget | Open-Meteo | The city name you typed, or its coordinates. |
| Local AI and speech models | Ollama, Hugging Face, GitHub | Download requests for the models you choose to install. |
| Cloud AI models | The provider you chose (OpenAI, Anthropic, DeepSeek or a compatible server you enter) | Your message, the chat so far, details from "About You" if you allow it, and for "Explain this" the picture. Only after you add your own key and allow that provider. |
| MCP servers | Servers you add | The tool requests you approve. |

Local AI models answer on your PC, and nothing is sent anywhere. With Privacy Shield on, Buzu stops reading your screen context and pauses these features.

## Children
Buzu is not directed at children under 13 and does not knowingly collect their data.

## Contact
Questions or concerns: open an issue at https://github.com/Sevek7/Buzu/issues.
