# FLOW 8 PC Controller

[![Release](https://img.shields.io/github/v/release/NanamiKite/FLOW-8-PC-Controller?style=flat)](https://github.com/NanamiKite/FLOW-8-PC-Controller/releases/latest)
[![Rust CI](https://github.com/NanamiKite/FLOW-8-PC-Controller/actions/workflows/build.yml/badge.svg)](https://github.com/NanamiKite/FLOW-8-PC-Controller/actions/workflows/build.yml)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64-0a7bbb?style=flat)](docs/installation.md)

[简体中文](README.zh-CN.md) · [Download](#download-and-installation) · [Quick start](#quick-start) · [Docs](#docs) · [Issues](../../issues)

I just wanted to control this mixer from my Surface. I hope you find it useful too.

An unofficial native BLE desktop client for the Behringer FLOW 8 digital mixer. It connects over Bluetooth LE, synchronizes the mixer's state, and sends control changes through the FLOW 8 protocol. The project is independent of Behringer and Music Tribe.

## Screenshots

![FLOW 8 PC Controller mixer view](docs/images/mixer.png)

| Input channel | Output details | FX settings |
| :---: | :---: | :---: |
| <img src="docs/images/channel-details.png" alt="Input channel settings" width="260"> | <img src="docs/images/output-details.png" alt="Output settings" width="260"> | <img src="docs/images/fx-settings.png" alt="FX settings" width="260"> |

| Routing | Stage view | Device snapshots |
| :---: | :---: | :---: |
| <img src="docs/images/routing.png" alt="Routing page" width="430"> | <img src="docs/images/stage.png" alt="Stage view" width="430"> | <img src="docs/images/snapshots.png" alt="Device snapshots" width="430"> |

## Key features

- Native BLE connection, handshake, full mixer-state sync, and live device notifications.
- **MIXER** with strips for MAIN, MON1/2, and FX1/2 and a Details panel for the selected channel or bus; **STAGE** with the sends to the selected bus on each channel card; **ROUTING** for USB/Bluetooth, monitor, FX-return and output routing plus a read-only overview; device snapshots.
- English and Simplified Chinese, dark and light themes, 75–150 % UI scale.
- On Windows, Bluetooth goes through the separately installed [DirectHCI runtime](https://github.com/NanamiKite/DirectHCI); Linux uses the system stack through BlueZ/btleplug.

## Download and installation

Download the Windows x64 installer from [Releases](../../releases). The installer contains the GUI only; DirectHCI and Bluetooth drivers are installed separately. See the [installation guide](docs/installation.md) for the steps. Controller compatibility depends on DirectHCI and on the PC.

## Quick start

1. On Windows, start the service in DirectHCI Control Panel and select a supported Bluetooth controller. On Linux, make sure the system Bluetooth service is running.
2. Start FLOW 8 PC Controller. On Windows the current DirectHCI path needs **Run as administrator**. For a new client identity, enable **PAIR REMOTE / PAIR APP** on the mixer.
3. Click **Connect**. The app scans for `FLOW 8 LE` while connecting; **Scan** only lists nearby devices first. Wait for **Connected** before changing mixer controls.

Starting the app again brings the running window back to the front; `--allow-multiple` starts a second instance. The first connection creates a reusable client identity in your user profile, so keep it. The [user guide](docs/user-guide.md) covers every page, snapshots, reconnecting, and common problems.

What has been checked on a real FLOW 8 is listed in [device observations](docs/validation.md).

## Docs

- [Installation](docs/installation.md): Windows setup, DirectHCI prerequisites, logs and user data.
- [User guide](docs/user-guide.md): connecting, the pages, snapshots, troubleshooting.
- [Development](docs/DEVELOPMENT.md): building on Linux and Windows, Bluetooth backends, the Windows installer.
- [Architecture](docs/architecture.md), [BLE](docs/ble.md), [protocol](docs/protocol.md), and [state model](docs/state-model.md): how the app talks to the mixer.
- [MIDI reference](docs/midi.md) and [FX presets](docs/fx-presets.md).

<details><summary><b>Build from source</b></summary>

Rust 1.95 or newer; Cargo downloads the pinned DirectHCI SDK on the first build. The GUI alone:

```bash
cargo run -p flow8-gui
```

On Windows keep the Cargo target directory off a network share: `$env:CARGO_TARGET_DIR="$env:LOCALAPPDATA\flow8-rust-target"`. Requirements, backends, and the installer build are in the [development guide](docs/DEVELOPMENT.md).

</details>

## License

GPL-3.0-only; see [LICENSE.txt](LICENSE.txt). DirectHCI is a separate project with its own distribution and dependency notices.
