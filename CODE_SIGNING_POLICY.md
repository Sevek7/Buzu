# Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

## What is signed

Only Buzu's own Windows installer (`Buzu_<version>_x64-setup.exe`, also used for the Microsoft Store) and the `buzu-desktop.exe` it contains. All of it is GPL-3.0 or under more permissive open-source licenses (see `licenses/`).

Every signed file is built by the GitHub Actions workflow [`.github/workflows/release.yml`](.github/workflows/release.yml) from this repository's source, on GitHub's own Windows machines. Nothing built on a personal computer is ever signed with this certificate.

- Pull requests and pushes to `main` can only use the **test-signing** policy.
- Release signing (**release-signing** policy) is used only for version tags (`v*`) and only after a maintainer approves the signing request in SignPath.

Third-party programs that Buzu downloads at run time (the Ollama runtime, speech, voice and wake word models; the trained "Buzu" wake word model is CC BY-NC-SA 4.0 and is therefore never inside the signed installer) are not signed by this project. Each is fetched from its original publisher's release and checked against a pinned SHA-256 before use.

## Team roles

| Role | Who |
| --- | --- |
| Committers and reviewers | [Sevek7](https://github.com/Sevek7) |
| Approvers (release signing) | [Sevek7](https://github.com/Sevek7) |

Every account with these roles uses multi-factor authentication on GitHub and SignPath.

## Privacy

Buzu runs on your PC and has no account, analytics or server of its own. It contacts other servers only in these cases:

- **First run:** downloads its voice and wake word models from GitHub, once.
- **Updates:** checks GitHub for a newer release about once a day (you can turn this off) or when you click Check now.
- **Weather widget:** if you turn it on, the city you typed is sent to Open-Meteo.
- **Cloud AI models:** messages go to OpenAI, Anthropic, DeepSeek or a compatible service only after you add your own key and allow that provider. Local models never leave your PC.
- **Downloads you start:** the local AI runtime, AI models and speech models come from their publishers' releases (GitHub, Hugging Face, Ollama).
- **MCP servers:** only servers you add yourself.

Buzu does not collect analytics or crash reports. **Report a problem** saves a file on your PC for you to share yourself; nothing is uploaded. See [PRIVACY.md](PRIVACY.md) for details.
