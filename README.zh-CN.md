# FLOW 8 PC Controller

[![Release](https://img.shields.io/github/v/release/NanamiKite/FLOW-8-PC-Controller?style=flat)](https://github.com/NanamiKite/FLOW-8-PC-Controller/releases/latest)
[![Rust CI](https://github.com/NanamiKite/FLOW-8-PC-Controller/actions/workflows/build.yml/badge.svg)](https://github.com/NanamiKite/FLOW-8-PC-Controller/actions/workflows/build.yml)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64-0a7bbb?style=flat)](docs/installation.md)

[English](README.md) · [下载](#下载与安装) · [快速开始](#快速开始) · [文档](#文档) · [Issues](../../issues)

我只是想用 Surface 控制这台调音台，希望也能帮到你。

面向 Behringer FLOW 8 数字调音台的非官方原生 BLE 桌面客户端：通过蓝牙低功耗连接，同步调音台状态，并用 FLOW 8 协议发送控制指令。本项目与 Behringer、Music Tribe 无关。

## 界面截图

![FLOW 8 PC Controller 混音器界面](docs/images/mixer.png)

| 输入通道 | 输出详情 | 效果器设置 |
| :---: | :---: | :---: |
| <img src="docs/images/channel-details.png" alt="输入通道设置" width="260"> | <img src="docs/images/output-details.png" alt="输出设置" width="260"> | <img src="docs/images/fx-settings.png" alt="效果器设置" width="260"> |

| 路由 | 舞台视图 | 设备快照 |
| :---: | :---: | :---: |
| <img src="docs/images/routing.png" alt="路由页面" width="430"> | <img src="docs/images/stage.png" alt="舞台视图" width="430"> | <img src="docs/images/snapshots.png" alt="设备快照" width="430"> |

## 主要功能

- 原生 BLE 连接与握手、完整混音状态同步、实时设备通知。
- **混音器**：MAIN、MON1/2、FX1/2 各总线的通道条，以及所选通道或总线的「详情」面板；**舞台**：每张通道卡上直接拖动到当前总线的发送量；**路由**：USB/蓝牙、监听、FX 返回与输出路由，外加只读的路由总览；设备快照。
- 英文和简体中文，深色与亮色主题，界面缩放 75–150 %。
- Windows 通过单独安装的 [DirectHCI](https://github.com/NanamiKite/DirectHCI) 使用蓝牙；Linux 走系统蓝牙栈 BlueZ/btleplug。

## 下载与安装

从 [Releases](../../releases) 下载 Windows x64 安装包。安装包只含图形程序，DirectHCI 和蓝牙驱动需另行安装，步骤见[安装说明](docs/installation.md)。实际兼容性取决于 DirectHCI 和所用电脑。

## 快速开始

1. Windows：在 DirectHCI Control Panel 中启动服务，并选择受支持的蓝牙控制器。Linux：确认系统蓝牙服务在运行。
2. 启动 FLOW 8 PC Controller。Windows 当前的 DirectHCI 路径需要**以管理员身份运行**。首次使用新的客户端身份时，在调音台上启用 **PAIR REMOTE / PAIR APP**。
3. 点击 **连接**。程序在连接过程中自动扫描 `FLOW 8 LE`；只想先看看附近设备时再单独点 **扫描**。等状态变为**已连接**后再操作混音控制。

再次启动程序会把已运行的窗口唤到前台；加 `--allow-multiple` 可再开一个。首次连接会在用户配置目录生成可复用的客户端身份，请保留。各页面、快照、重连和常见问题见[用户指南](docs/user-guide.zh-CN.md)。

哪些操作已在实机 FLOW 8 上观察过，见[设备观察记录](docs/validation.md)。

## 文档

- [安装说明](docs/installation.md)：Windows 安装、DirectHCI 前置条件、日志与用户数据。
- [用户指南](docs/user-guide.zh-CN.md)：连接、各页面、快照与常见问题。
- [开发指南](docs/DEVELOPMENT.md)：Linux/Windows 构建、蓝牙后端与 Windows 安装包。
- [架构](docs/architecture.md)、[BLE](docs/ble.md)、[协议](docs/protocol.md)、[状态模型](docs/state-model.md)：程序如何与调音台通信。
- [MIDI 参考](docs/midi.md)与 [FX 预设](docs/fx-presets.md)。

<details><summary><b>从源码构建</b></summary>

需要 Rust 1.95 或更新版本；首次构建时 Cargo 会自动下载固定版本的 DirectHCI SDK。只运行图形程序：

```bash
cargo run -p flow8-gui
```

Windows 上不要把 Cargo 目标目录放在网络共享上：`$env:CARGO_TARGET_DIR="$env:LOCALAPPDATA\flow8-rust-target"`。完整要求、后端与安装包构建见[开发指南](docs/DEVELOPMENT.md)。

</details>

## 许可证

GPL-3.0-only，详见 [LICENSE.txt](LICENSE.txt)。DirectHCI 是独立项目，其发布与依赖许可声明以该项目为准。
