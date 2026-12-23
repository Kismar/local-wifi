# local-wifi

Local-only Wi-Fi network from a Windows laptop for wireless Android debugging (adb). No router, no internet sharing.

**Status:** early version in Rust. The first proof of concept (C#) is in `poc`.

## Use

```powershell
cargo run -- up        # start the network, show the Wi-Fi QR code, and keep adb connected
cargo run -- up --internet   # the same, but share the laptop's internet (Windows Mobile Hotspot)
cargo run -- connect   # find a paired phone and connect adb
cargo run -- find      # show the adb ports that phones announce
```

The build needs Rust and the Microsoft C++ Build Tools. Set **Wireless debugging** to on after the phone joins the network.

## How it works

The program uses the Windows Wi-Fi Direct API in "legacy" mode. The laptop becomes a WPA2 access point that usual Wi-Fi clients can join. The laptop keeps its own Wi-Fi connection.

## Requirements

- Windows 10 or later, and a Wi-Fi adapter that supports `Wi-Fi Direct GO` (see `netsh wlan show wirelesscapabilities`)
- Windows Mobile Hotspot set to off
- Android 11 or later, with **Wireless debugging** set to on
- `adb`

## Use the proof of concept

```powershell
powershell -ExecutionPolicy Bypass -File poc\build.ps1
poc\LocalWifi.exe [--ssid NAME] [--pass PASSPHRASE] [--seconds N]
```

The build uses the C# compiler that is part of Windows. The program makes a random passphrase and keeps it in `%LOCALAPPDATA%\local-wifi\passphrase.txt`.

1. Connect the phone to the network that the program shows.
2. If the phone is not paired, select **Pair device with pairing code** and run `adb pair IP:PAIRING_PORT`.
3. Read the port on the main **Wireless debugging** screen. It is different from the pairing port.
4. Run `adb connect IP:PORT`.

## Test results

Tested with an Intel AX201 adapter and a Samsung SM-S906B (Android 16).

- Pairing and adb commands work.
- The phone got no ping reply from the internet through the laptop.
- Speed: approximately 10 MB/s to the phone and 3.3 MB/s from the phone.

## Known problems

- `adb mdns services` did not find the phone, so the tool does its own mDNS search.
- Android 16 set **Wireless debugging** to off when the network restarted. The user must set it to on again.
- Without `--internet`, Android can use this network as its default network, and then the phone has no internet. Use `up --internet`, or `adb reverse` for a server on the laptop.
- With `--internet`, stop the tool with Ctrl+C. If you close the window, Windows Mobile Hotspot can stay on.
- Ping times were high (6 to 211 ms). The cause is not known.
