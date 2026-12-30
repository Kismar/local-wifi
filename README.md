# local-wifi

A Windows command-line tool that connects `adb` to an Android phone through a Wi-Fi network that your laptop makes. You do not need a router or a USB cable.

- `up` starts the network, shows a QR code to join it, and keeps `adb` connected.
- The phone and the laptop do not have to be on the same Wi-Fi network. This helps in an office or a hotel, where devices frequently cannot find each other.
- The laptop keeps its own Wi-Fi connection.
- An [agent skill](#use-it-with-ai-agents) lets AI agents connect to the phone.

## Requirements

- Windows 10 or later. The `--internet` option needs Windows 11 version 24H2 or later.
- A Wi-Fi adapter that supports `Wi-Fi Direct GO`. To make sure, run `netsh wlan show wirelesscapabilities`.
- Android 11 or later.
- `adb`: `winget install Google.PlatformTools`. The tool also finds the `adb` that Android Studio installs.
- [scrcpy](https://github.com/Genymobile/scrcpy), only for `mirror`: `winget install Genymobile.scrcpy`

## Install

Download the `.zip` file from [Releases](https://github.com/Kismar/local-wifi/releases), extract `local-wifi.exe`, and put it in a folder that is in your `PATH`. The program has no digital signature, so Windows can show a warning when you start it.

As an alternative, build it with Rust 1.88 or later and the Microsoft C++ Build Tools:

```powershell
cargo install --git https://github.com/Kismar/local-wifi
```

## Quick start

1. Set Windows Mobile Hotspot to off.
2. Run `local-wifi up`. If the phone must have internet, run `local-wifi up --internet`.
3. Scan the QR code with the phone and join the network.
4. On the phone, open **Settings > Developer options** and set **Wireless debugging** to on. If you do not see **Developer options**, open **About phone** and tap **Build number** seven times.
5. The first time, the tool shows a second QR code. On the phone, open **Wireless debugging > Pair device with QR code** and scan it.
6. Wait for `adb connected`. Then use `adb`, Android Studio or other tools as usual.

Press Ctrl+C or close the window to stop the network. You can also run `local-wifi stop` in a different terminal.

## Commands

| Command | Function |
| --- | --- |
| `local-wifi up` | Starts the network and keeps `adb` connected until you stop it. If the network is already on, shows its QR code again |
| `local-wifi up --internet` | Does the same, and shares the laptop's internet with the phone (Windows Mobile Hotspot) |
| `local-wifi up --ssid NAME` | Uses a different network name. The default is `local-wifi-debug` |
| `local-wifi up --window` | Opens a new terminal window for the network and its QR codes, and does not wait for it. This is useful for scripts and AI agents |
| `local-wifi stop` | Stops the network from any terminal |
| `local-wifi connect [PHONE]` | Connects `adb` to all paired phones or to one phone, and shows the `IP:PORT` and name |
| `local-wifi disconnect [PHONE]` | Disconnects `adb` from a phone. `up` does not connect it again until you use `connect` or start the network again |
| `local-wifi devices` | Shows the phones that are connected and the phones that you disconnected |
| `local-wifi find` | Shows the `adb` ports that phones announce |
| `local-wifi mirror [PHONE]` | Shows the phone screen on the laptop (scrcpy) |

While `up` operates, run the other commands in a second terminal.

`PHONE` is the name, the IP address or the `IP:PORT` of a phone, for example `local-wifi disconnect "My phone"`. If only one phone is connected, you do not have to give it.

`mirror` uses `--max-size=1280 --max-fps=60 --video-bit-rate=4M`. To change these values or add scrcpy options, put them after `--`:

```powershell
local-wifi mirror -- --video-bit-rate=8M --video-buffer=100
```

## Use it with AI agents

The skill in [`skills/local-wifi`](skills/local-wifi/SKILL.md) tells an agent how to start the network, show you the QR code, connect to the phone, show its screen, disconnect it, and repair a lost connection. The agent always uses this network, unless you ask for a different device. You scan the code and operate the phone. Install `local-wifi` first.

In Claude Code:

```text
/plugin marketplace add Kismar/local-wifi
/plugin install local-wifi@local-wifi
```

For other agents that support `SKILL.md` files, copy the `skills/local-wifi` folder into the skills folder of the agent.

## How it works

- **`up`** uses the Windows Wi-Fi Direct API in "legacy" mode. The laptop becomes a WPA2 access point that usual Wi-Fi clients can join.
- **`up --internet`** uses Windows Mobile Hotspot, with settings for one session only. Your saved hotspot settings do not change.
- **One network at a time:** `up` holds a named Windows event while it operates. A second `up` finds this event, and `stop` uses it to tell the first one to stop.
- **Search:** `adb mdns services` did not find phones on this network, so the tool does its own mDNS search.
- **Disconnected phones:** `disconnect` writes the phone to `%LOCALAPPDATA%\local-wifi\disconnected.txt`. `up` reads this file before it connects a phone, and clears it when it starts.
- **Passphrase:** the tool makes a random passphrase and keeps it in `%LOCALAPPDATA%\local-wifi\passphrase.txt`, so the phone can remember the network. To get a new passphrase, delete this file.

## Problems and solutions

| Problem | Solution |
| --- | --- |
| `Windows Mobile Hotspot is already on` | Set it to off in the Windows settings. It can stay on if the `local-wifi` process is killed. To prevent this, use `local-wifi stop`. |
| `No phone found` | Make sure that the phone is on the `local-wifi-debug` network and that **Wireless debugging** is on. Android can set it to off when the network restarts. |
| The phone has no internet | Use `up --internet`. If the phone only needs a server on the laptop, use `adb reverse tcp:PORT tcp:PORT`. |
| `adb` shows more than one device | Use `adb -s IP:PORT`, with the address that `local-wifi connect` shows. |

Ping times can be high (6 to 211 ms in our test). The cause is not known.

## Tested hardware

| Wi-Fi adapter | Phone | Speed to the phone | Speed from the phone |
| --- | --- | --- | --- |
| Intel AX201 | Samsung SM-S906B, Android 16 | approximately 10 MB/s | approximately 3.3 MB/s |

If you use different hardware, open an issue and tell us the result.

## Development

```powershell
cargo test
cargo run -- up
```

To make a release, change `version` in `Cargo.toml` and push a tag with the same version, for example `v0.1.0`. GitHub Actions then builds the program and makes a draft release.

## License

[MIT](LICENSE)
