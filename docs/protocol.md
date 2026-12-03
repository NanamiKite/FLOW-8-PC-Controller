# FLOW 8 protocol overview

FLOW 8 uses a proprietary Bluetooth Low Energy (BLE) protocol for mixer control, state synchronization, and device notifications. FLOW 8 PC Controller implements this native BLE protocol directly; USB MIDI is not its primary mixer-control path.

## Communication model

```text
Connect → session handshake → initial mixer-state synchronization
        → Ready → bidirectional live control
```

The transport carries characteristic values. The FLOW protocol layer parses incoming messages and encodes outgoing commands; the Store holds the confirmed mixer state shown by the GUI.

## Capabilities

| Capability | Status |
|---|---|
| Session establishment | Observed on a real device (one Windows setup). |
| Full initial mixer-state synchronization | Observed: a complete state is applied before the session becomes Connected. |
| Incremental device notifications | Reception observed; not every control has been followed end to end. |
| Mixer control writes | Selected write/response pairs observed; not every parameter. |
| Snapshot operations | Implemented; not yet tried on a real device. |
| Fragmented state messages | Observed; the fragment count is not a protocol constant. |

The scope of these observations is in [device observations](validation.md).

## Implementation principles

- Reassembly follows message headers; the parser does not assume a fixed fragment count.
- Incomplete or invalid state never updates the confirmed Store or makes the session Connected.
- Unknown fields and unsupported behavior are not assigned guessed meanings.
- The encoder only sends messages whose transmit format is known; a receive-side schema alone is not enough.
- Whether a feature is implemented, which codec paths it covers, and whether a real device has confirmed it are tracked separately.

For component responsibilities, see [architecture](architecture.md). For connection behavior, see [BLE transport](ble.md).
