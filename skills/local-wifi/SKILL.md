---
name: local-wifi
description: Connect adb to a real Android phone over Wi-Fi from a Windows laptop with the local-wifi command-line tool. Use when a task needs a phone (install or run an app, logcat, screenshots, adb shell) and adb shows no usable device, when a wireless adb connection is lost or offline, or when the user mentions local-wifi or wireless debugging.
---

# Connect to an Android phone with local-wifi

`local-wifi` makes a Wi-Fi network on the laptop, and `adb` connects to the phone through it. You start the network and use `adb`. The user scans the QR code and operates the phone.

## Connect

1. Run `adb devices`. If a phone that suits the task shows `device`, use it and skip the other steps.
2. Run `local-wifi connect`. It takes a few seconds and is safe to run again.
   - Exit code 0: it prints `Ready: IP:PORT (NAME)` for each phone. `IP:PORT` is the serial number for `adb`. If there is more than one phone and the task does not say which one, ask the user.
   - Exit code 1: find the message in the table below. If the phone is not connected, always show the QR code (see below).
3. Put the serial number in each command, because emulators or other phones can also be connected: `adb -s IP:PORT shell getprop ro.product.model`

| Message | What to do |
| --- | --- |
| `local-wifi` is not a known command | Tell the user to install it from https://github.com/Kismar/local-wifi/releases |
| `Cannot run adb` | Ask the user before you install it: `winget install Google.PlatformTools` |
| `The local network is not on` | Show the QR code. This also starts the network. |
| `Cannot connect` | Show the QR code. Also ask the user to make sure that **Wireless debugging** is on. Android can set it to off when the network restarts. |
| `unexpected argument '--window'` or `unrecognized subcommand 'stop'` | The tool is too old. Tell the user to install the latest version from the same page. |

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

- **The user wants to see the phone screen on the laptop:** they can run `local-wifi mirror`, which needs scrcpy.
- Do not run `adb kill-server`. It disconnects all devices, also those that other programs use.
