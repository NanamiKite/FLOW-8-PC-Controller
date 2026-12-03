# Device observations

What has been seen on a physical FLOW 8 so far. Everything below comes from runs on one Windows machine with DirectHCI; it is not a compatibility list for other firmware, controllers, or PCs.

## GATT profile

The device advertises as `FLOW 8 LE`. Its service UUID is `14839ad4-8d7e-415c-9a42-167340cf2339` and its `WRITE | NOTIFY` characteristic is `0034594a-a8e7-4b1a-a6b1-cd5243059a57`. The characteristic has no CCCD: notifications arrive unsolicited, so the client listens passively instead of subscribing. One session negotiated an ATT MTU of 131 and delivered the initial mixer state in several FLOW protocol fragments; neither the MTU nor the fragment count is a constant, and the client learns both from the actual exchange.

The production Windows path is the independent [DirectHCI](https://github.com/NanamiKite/DirectHCI) runtime. Earlier WinRT/Win32 and btleplug attempts did not work with this profile and are not supported paths.

## Capabilities on a real mixer

| Capability | Observed so far | Limits |
|---|---|---|
| Discover `FLOW 8 LE` and its GATT UUIDs | Device scan and GATT discovery work on the Windows setup. | One setup only. |
| Connect and receive notifications | Passive notifications arrive over DirectHCI. | One setup only. |
| Session handshake | The device and host complete the session exchange. | One setup only. |
| Full initial MixerState | A complete fragmented state is decoded, applied to the Store, and the session reaches Connected. | One setup only. |
| Control write and device echo | One `WRITE_WITH_RESPONSE` control write and the matching device update were seen. | Individual parameters are not calibrated one by one. |
| FX preset switching | A preset write and the following device responses were seen. | The preset catalog and name mapping are not calibrated. |
| Hardware control changes the PC state | Individual RX notifications were seen. | No end-to-end action/state/UI run is on record. |
| Meter request and sustained updates | The request and update path is implemented. | Stream timing and scale have not been checked on a device. |
| Snapshot save/load/delete/rename | Implemented. | Not all four actions have been tried on a device. |
| Disconnect and reconnect | Two fresh connections with the same client identity reached Connected. | General reconnect and recovery behavior has not been checked. |
| Linux/BlueZ backend | Implemented; compiles. | No real-device run yet. |

The manual checklist for extending this table is the [hardware test checklist](hardware-test-plan.md). The protocol these observations refer to is summarized in [protocol](protocol.md).
