# User guide

[简体中文](user-guide.zh-CN.md)

FLOW 8 PC Controller controls a physical FLOW 8 over its native Bluetooth LE protocol. The mixer surface is visible without a connection; until synchronization finishes, values are placeholders and device controls stay disabled.

## Install and connect

On Windows, install FLOW 8 PC Controller and the separate [DirectHCI runtime](https://github.com/NanamiKite/DirectHCI). In DirectHCI Control Panel, start the service and select a supported Bluetooth controller; the FLOW installer does neither. The current controller-acquisition path needs the GUI started as administrator. Details are in [Windows installation](installation.md). On Linux the app uses the system Bluetooth service; this path has not been tried on a real mixer yet.

1. Turn on the mixer and make it available for remote Bluetooth control. For a new client identity, enable **PAIR REMOTE / PAIR APP** on the mixer.
2. Open the application. **Scan** lists nearby devices while disconnected; **Connect** scans for `FLOW 8 LE` and connects in one step.
3. Wait for **Connected**. The app must receive and apply a complete mixer state before controls become active; **Connecting**, **Link ready**, and **Syncing** are earlier stages.

Starting the app again while it runs brings the existing window to the front. Pass `--allow-multiple` (or set `FLOW8_ALLOW_MULTIPLE=1`) to run a second instance.

The app creates a stable client identity on first use and reuses it. A new identity can require pairing on the mixer again, so keep that file.

## Working with the mixer

The top bar shows the Bluetooth status with the **Connect**, **Scan**, and **Disconnect** buttons; **Setup** opens **Preferences** and **Snapshots**. The views are **MIXER**, **STAGE**, and **ROUTING**.

- **MIXER:** one strip per input, the **MASTER** section for the selected bus, and a **Details** panel for the selected channel or bus. The bus tabs **MAIN**, **MON1**, **MON2**, **FX1**, and **FX2** choose the bus that the strips and the Stage cards show.
  - *Input* tab: name, Mute, Solo, Phase, Low Cut, Gain, 48 V (channels 1/2, after a confirmation), Compressor, 4-band PEQ, Pan/Balance, and the send level to the selected bus.
  - *Output / FX* tab: for the MAIN and MON buses Mute, Limiter, 9-band GEQ, Delay, and Balance where the bus has one; for an FX unit Mute, Preset, Pan, three parameters, and the return routing to MAIN/MON1/MON2.
- **STAGE:** a card per input. In **Control** mode, drag a card up or down to set its send to the selected bus; in **Layout** mode, drag cards to arrange them (arrow keys move the focused card, Shift for 1 px). The toolbar shows the mixer's tempo.
- **ROUTING:** the **Routing** tab holds USB/Bluetooth, monitor/headphone, FX return, and physical output routing together with the output delays; **Routing Overview** is the read-only send matrix and output summary.

Writes travel over Bluetooth and the mixer confirms them. While a fader is dragged and shortly after release, the app keeps showing the gesture's latest value instead of older echoes of that same gesture; a different device value or a failed write ends this immediately. The mixer's confirmed state is what counts.

## Device snapshots

**Setup → Snapshots** lists the 15 device slots; **Refresh slots** reloads their names. A slot reads Free, Occupied, or Unknown until the mixer reports it. **Save** writes the current mixer state into the selected slot and overwrites what was there; **Load** applies a stored snapshot to the live mixer; **Delete** and **Rename** change the mixer's snapshot list. Every action asks for confirmation first. The app has no PC-local snapshot library.

## Preferences

- **Application:** language, dark or light appearance, UI scale 75–150 %.
- **Mixer display:** mute buttons, channel icons, the output delay indicator, and which inputs are visible.
- **Device / control:** device name, footswitch mode (FX or Snapshot), and device-linked output selection. Control gesture and EQ editing mode are shown as stored values and cannot be changed yet.
- **Connection:** backend, status, progress, and the last error, plus the devices found by **Scan**.

A value the mixer has not reported yet shows as "—", never as off or as a default selection.

## Disconnect and common problems

Click **Disconnect** before scanning again or ending a session. A new connection syncs the state again; the previous session's values are not reused.

| Symptom | What to check |
|---|---|
| `FLOW 8 LE` is not found | Mixer power and remote availability, PC Bluetooth, and on Windows the DirectHCI controller selected in its Control Panel. |
| Windows backend initialization fails | DirectHCI service and controller status; see its [troubleshooting documentation](https://github.com/NanamiKite/DirectHCI). |
| Connection never reaches Connected | Leave the mixer in pairing mode for a new client identity; read the connection error in Preferences and in the log. A partial state sync does not enable controls. |
| Controls are disabled | The status must read Connected. |
| A control jumps back | The mixer reported a different confirmed value, or the write is still unconfirmed. Check the connection before repeating the change. |
| A second window does not open | Expected: the running window is brought to the front instead. Start with `--allow-multiple` to run two instances. |

## Logs

Windows logs are under `%LOCALAPPDATA%\FLOW 8 PC Controller\logs`. Linux logs are under `$XDG_STATE_HOME/flow8-pc-controller`, or `~/.local/state/flow8-pc-controller` when `XDG_STATE_HOME` is unset. Diagnostic logs are trimmed at startup and every hour: up to 7 days, 6 files, and 96 MiB are kept, excluding the current log. Copy a log elsewhere to keep it. Cleanup leaves hardware captures and the client identity file alone. Logs can contain mixer state and device identifiers; review them before sharing.

## Known limits

- Linux has not been tried on a real mixer yet.
- FX preset names and some parameter meanings still need device calibration.
- Not every snapshot operation has been tried on a real mixer; [device observations](validation.md) list what has.
- Control gesture and EQ editing mode are stored preferences without an editor.
