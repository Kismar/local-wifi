---
name: local-wifi
description: Connect adb to a real Android phone over Wi-Fi from a Windows laptop with the local-wifi command-line tool. Use when a task needs a phone (install or run an app, logcat, screenshots, adb shell) and adb shows no usable device, when a wireless adb connection is lost or offline, or when the user mentions local-wifi or wireless debugging.
---

# Connect to an Android phone with local-wifi

`local-wifi` makes a Wi-Fi network on the laptop, and `adb` connects to the phone through it. The user operates the network and the phone. You connect and use `adb`.

## Connect

1. Run `adb devices`. If a phone that suits the task shows `device`, use it and skip the other steps.
2. Run `local-wifi connect`. It takes a few seconds and is safe to run again.
   - Exit code 0: it prints `Ready: IP:PORT (NAME)` for each phone. `IP:PORT` is the serial number for `adb`. If there is more than one phone and the task does not say which one, ask the user.
   - Exit code 1: find the message in the table below.
3. Put the serial number in each command, because emulators or other phones can also be connected: `adb -s IP:PORT shell getprop ro.product.model`

| Message | What to do |
| --- | --- |
| `local-wifi` is not a known command | Tell the user to install it from https://github.com/Kismar/local-wifi/releases |
| `Cannot run adb` | Ask the user before you install it: `winget install Google.PlatformTools` |
| `The local network is not on` | Ask the user to start the network (see below) |
| `Cannot connect` | Ask the user to make sure that the phone is on the `local-wifi-debug` network and that **Wireless debugging** is on. Android can set it to off when the network restarts. If the phone is not paired, the `up` terminal shows a QR code to scan. |

After the user replies, run `local-wifi connect` again.

## Start the network

Ask the user to run this in their own terminal and to keep it open:

```text
local-wifi up
```

Do not run `up` yourself. It operates until Ctrl+C, the user must scan its QR codes with the phone, and if its process is killed, Windows Mobile Hotspot can stay on.

Suggest `local-wifi up --internet` if the app needs internet. With `up` only, the phone can lose internet access while it is on this network.

The first time, the user must also:

1. Scan the first QR code and join the network.
2. Set **Settings > Developer options > Wireless debugging** to on.
3. Scan the second QR code from **Wireless debugging > Pair device with QR code**.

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
