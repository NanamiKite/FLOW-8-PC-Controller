# Hardware test checklist

A manual checklist for the production application on a physical FLOW 8. Record the app version, FLOW 8 firmware if known, OS, Bluetooth controller, DirectHCI version on Windows, the time, and the outcome of each step. Keep raw logs private until they are reviewed for device state or client identifiers.

## Preconditions

- A physical FLOW 8 is powered and available for remote Bluetooth control.
- Windows: DirectHCI is installed, its service is running, and a supported controller is selected in DirectHCI Control Panel. FLOW 8 PC Controller does not switch drivers.
- A client identity has been authorized with **PAIR REMOTE / PAIR APP** on the mixer. Keep the identity file between reconnect attempts.
- No other application is controlling the same FLOW 8 at the same time.

## Checklist

1. Start the GUI and, while disconnected, confirm the mixer page stays visible with device controls disabled.
2. Click **Scan**, then **Connect**. Record whether `FLOW 8 LE` is found and which backend or error is shown.
3. Without touching any mixer control, wait for the status to read **Connected**. The fragment count of the initial state comes from the received message, not from this checklist.
4. Compare a few displayed values with the physical mixer before changing anything. This checks the initial synchronization.
5. Make one safe, reversible change such as Mute on a suitable channel. Record the GUI intent, the TX completion, the physical result, the RX confirmation, and the final displayed value, then restore the original setting.
6. Change a control on the mixer and record whether the GUI follows without a PC-originated command.
7. Disconnect and reconnect. Confirm that stale values do not become authoritative before a new full state sync, and note whether the controller returns to its previous ownership state when the FLOW session ends.

Meter requests, FX catalog calibration, snapshot mutations, output routing, phantom power, and factory reset are not part of this baseline; test them separately with the original settings recorded and a recovery plan. Skip destructive operations unless they are the point of the test.

## Recording results

For each item note **pass / fail / not run**, the first failing stage or command, whether the device changed physically, and whether the app's confirmed state matched the device. A successful transport write does not show that the device applied the change. Add results to [device observations](validation.md) only when they come from a real device.
