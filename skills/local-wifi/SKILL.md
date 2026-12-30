---
name: local-wifi
description: Connect adb to a real Android phone over the laptop's own Wi-Fi network, list and disconnect phones, and show the phone screen with scrcpy, with the local-wifi command-line tool on Windows. Use for each task that needs an Android phone (install or run an app, logcat, screenshots, adb shell, show or mirror the screen), also when adb already shows a device, when a wireless adb connection is lost or offline, or when the user mentions local-wifi, scrcpy or wireless debugging.
---

# Connect to an Android phone with local-wifi

`local-wifi` makes a Wi-Fi network on the laptop, and `adb` connects to the phone through it. You start the network and use `adb`. The user scans the QR code and operates the phone.

Always use this network. Do not use a USB phone, an emulator or a different Wi-Fi connection, unless the user asks for it.

Use `local-wifi` for each task in this table. Do not use `adb devices`, `adb connect`, `adb disconnect`, `adb pair` or `scrcpy` for these tasks. Use `adb -s IP:PORT` for all other tasks, for example to install an app or to read logcat.

| Task | Command |
| --- | --- |
| Start the network or show its QR code | `local-wifi up --window` |
| Connect all phones, or one phone | `local-wifi connect [PHONE]` |
| List the phones | `local-wifi devices` |
| Show the phone screen on the laptop | `local-wifi mirror [PHONE]` |
| Disconnect a phone | `local-wifi disconnect [PHONE]` |
| Stop the network | `local-wifi stop` |

`PHONE` is the name, the IP address or the `IP:PORT` of the phone. Put a name with spaces in quotation marks. The name and the IP address are better than `IP:PORT`, because the port changes.

## Connect

1. Run `local-wifi connect`. It takes a few seconds and is safe to run again.
   - Exit code 0: it prints `Ready: IP:PORT (NAME)` for each phone. `IP:PORT` is the serial number for `adb`. If there is more than one phone and the task does not say which one, ask the user.
   - Exit code 1: find the message in the table below. If the phone is not connected, always show the QR code (see below).
2. Put the serial number in each `adb` command, because emulators or other phones can also be connected: `adb -s IP:PORT shell getprop ro.product.model`

| Message | What to do |
| --- | --- |
| `local-wifi` is not a known command | Tell the user to install it from https://github.com/Kismar/local-wifi/releases |
| `Cannot run adb` | Ask the user before you install it: `winget install Google.PlatformTools` |
| `The local network is not on` | Show the QR code. This also starts the network. |
| `Cannot connect` | Show the QR code. Also ask the user to make sure that **Wireless debugging** is on. Android can set it to off when the network restarts. |
| `unexpected argument` or `unrecognized subcommand` for a command in this skill | The tool is too old. Tell the user to install the latest version from the same page. |

## Show the QR code

Run this command. It is safe to run again:

```text
local-wifi up --window
```

It opens a new terminal window on the laptop with the QR code, and then it ends. If the network is off, it starts the network. If the network is already on, it only shows the QR code again.

- Always use `--window`. Without it, `up` operates in your shell until someone stops it, and the user possibly cannot see the QR code.
- Do not copy the QR code into your reply. One incorrect character makes it unusable.
- Add `--internet` if the app needs internet. Without it, the phone can lose internet access while it is on this network. If the network is already on, run `local-wifi stop` first, because the options of a network that is on do not change.
- If the exit code is 1, the new window shows the cause. Ask the user to read it to you.

Then tell the user to scan the code in the `local-wifi` window with the phone and to join the network. The phone frequently joins without a scan if it was on this network before. When the user replies, run `local-wifi connect` again.

The first time, the user must also:

1. Set **Settings > Developer options > Wireless debugging** to on.
2. Scan the second QR code from **Wireless debugging > Pair device with QR code**. This code comes some seconds later, in the window that started the network. If the user cannot find that window, run `local-wifi stop` and then `local-wifi up --window`.

## Show the phone screen

When the user wants to see the phone screen on the laptop, run `local-wifi mirror` in the background. It connects the phone if necessary and opens a scrcpy window. It does not end until the user closes this window, so do not wait for it.

- After a few seconds, read its output. `Mirroring IP:PORT` with no error after it means that the window is open.
- If more than one phone is connected, give the `PHONE`. Without it, the command uses the first phone.
- If it shows `Cannot run scrcpy`, ask the user before you install it: `winget install Genymobile.scrcpy`
- To look at the screen yourself, take a screenshot (see below).

## Disconnect a phone

Do this only if the user asks for it. Run `local-wifi disconnect`. If more than one phone is connected, give the `PHONE`.

- The phone stays on the Wi-Fi network, but `adb` does not connect to it again automatically. `local-wifi devices` shows it as `Disconnected`.
- To connect it again, run `local-wifi connect PHONE`.
- `local-wifi connect` without a `PHONE` connects all phones, also those that the user disconnected. If `local-wifi devices` shows a `Disconnected` phone, always give the `PHONE` that you want.
- A new start of the network also connects all phones again.

## Stop the network

Run `local-wifi stop`. It operates from any shell and waits until the network is off. Do this when the user does not need the phone connection anymore. If you did not start the network, ask the user first.

Do not kill the `local-wifi` process, because Windows Mobile Hotspot can then stay on.

## Use the connection

- **The connection is lost** (`device offline`, `device not found`): run `local-wifi connect` again and use the new serial number. The port changes each time Wireless debugging starts.
- **The app needs a server on the laptop:** run `adb -s IP:PORT reverse tcp:3000 tcp:3000`. The app can then use `http://localhost:3000`. Do this again after each new connection.
- **Git Bash changes phone paths** such as `/sdcard` into Windows paths. Put `MSYS_NO_PATHCONV=1` before the command, or use PowerShell.
- **Screenshot:** save it on the phone and then copy it, because `>` can damage binary data in PowerShell:

  ```powershell
  adb -s IP:PORT shell screencap -p /data/local/tmp/screen.png
  adb -s IP:PORT pull /data/local/tmp/screen.png .
  ```

- Do not run `adb kill-server`. It disconnects all devices, also those that other programs use.
