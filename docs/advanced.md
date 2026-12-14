# OpenChroma: advanced use

The [README](../README.md) covers installing and everyday use. This page is
the reference for everything else.

## How it fits together

```
 games (native)                    games / apps (REST)
 RzChromaSDK64.dll / RzChromaSDK.dll   http://localhost:54235/razer/chromasdk
        │  (OpenChroma's drop-in DLL)          │
        └──── named pipe ────┐   ┌─────────────┘
                             ▼   ▼
                     openchromad (service)
       profiles · SDK sessions · compositor · web UI (127.0.0.1:54240)
                             │
          one writer thread per device, USB HID feature reports
                             ▼
   keyboard · mouse · mousepad · case · ARGB controller · motherboard
```

The service, **OpenChroma** ("OpenChroma Lighting Service" in
`services.msc`), runs `openchromad.exe` from `C:\Program Files\OpenChroma` as
LocalSystem. It starts at boot and Windows restarts it if it fails.
Signed-in users can start and stop it without admin rights. On first start,
OpenChroma imports the ARGB controller's channel layout (LED counts, fan
groups, names) from Synapse's logs, because the controller can't report it.

The app is a client of the service's control API, so the service keeps working
when the app is closed. If the service isn't running, the app offers to start
it. The UI is built with [Slint](https://slint.dev) and its software renderer,
so the app runs without WebView2 and without a GPU driver. That includes old
Windows builds, VMs and Remote Desktop.

The service also still serves a basic web UI at `http://127.0.0.1:54240/`
(`openchroma ui`).

## Command line

`openchroma.exe` is in `C:\Program Files\OpenChroma`, which isn't on `PATH`:

```powershell
$oc = "$env:ProgramFiles\OpenChroma\openchroma.exe"
& $oc status
& $oc profile "Ocean"
& $oc brightness 40
& $oc devices                 # what OpenChroma sees (read-only)
& $oc service start|stop
```

The examples below write `openchroma` for short. You can also run OpenChroma
without the service: `openchroma run` runs it in a console, and
`openchroma autostart on` starts it when you sign in.

To stop Razer's lighting stack by hand, run `razer-services.ps1` (next to
`openchroma.exe`) from an elevated PowerShell. `stop` lasts until reboot,
`disable` keeps it off, `restore` undoes either one, and `status` shows what
is running.

## Letting games in

**REST API games** (including many Unity, web, and newer titles) work as soon as
OpenChroma owns port 54235. You don't need to install anything else.

**Native SDK games** load `RzChromaSDK64.dll` (64-bit) or `RzChromaSDK.dll`
(32-bit) by name. The installer and the app's Setup check put OpenChroma's
DLLs in the system folders. From the command line you can also put them in
one game's folder:

```
# system-wide (elevated; Razer's originals are backed up to %ProgramData%\OpenChroma\backup)
openchroma sdk install
openchroma sdk uninstall      # restores Razer's DLLs

# a single game (Windows loads DLLs from the game folder first)
openchroma sdk install "D:\Games\SomeGame"
openchroma sdk uninstall "D:\Games\SomeGame"

openchroma sdk status
```

Razer installers and updates may put their DLL back, so check `sdk status` after
updating Synapse.

The DLL never blocks the game. Effects go to a background thread. If the
service restarts, the DLL reconnects within about 2 seconds and replays what
the game was showing. If a game crashes, its session ends right away.

### How game lighting maps to your devices

Chroma SDK apps draw on per-category canvases. The app names them for what
they light: the Chroma Link canvas is "case and fan lighting", and its LEDs
0-4 are "game zones" 1-5. OpenChroma maps them like this:

| Canvas                | Your hardware                                                   |
|-----------------------|-----------------------------------------------------------------|
| Keyboard 6×22         | BlackWidow Chroma V2, 1:1                                       |
| Mouse 9×7             | Basilisk V3: logo (7,3), wheel (2,3), underglow around the edge |
| Mousepad 20 (or 15)   | Goliathus: average of the pad's LEDs                            |
| Chroma Link 5         | O11 strips and ARGB channels, spread over Link LEDs 1-4         |
|                       | Motherboard: onboard LEDs on Link LED 0, headers over 1-4       |

Any category a game doesn't draw on keeps showing your profile. For example,
if a game only lights the keyboard, the fans keep their profile colors. On the
app's Games page you can choose a different canvas for any device, or
"Nothing" to keep that device on your profile during games. These choices are
stored as `game_mapping` in the config. You can also pin each ARGB channel or
motherboard header to a specific Chroma Link LED.

The newest SDK session from an allowed app controls the lights. When it ends,
the previous one takes over again, and when none are left, your profile comes
back. A blocked app keeps running normally, but OpenChroma ignores its
lighting. Apps are remembered in `%ProgramData%\OpenChroma\apps.json`.
`openchroma sdk off` (or the app's toggle) blocks all games.

## Profiles

Edit profiles in the UI or in `%ProgramData%\OpenChroma\config.json`. The available
effects are `off`, `static`, `breathing`, `spectrum`, `wave` (rainbow),
`gradient`, `color_wave`, and `starlight`. A profile can override the effect for
a device or zone:

```json
{
  "name": "Desk",
  "effect": { "type": "wave", "period": 4.0, "repeat": 1.0, "reverse": false },
  "overrides": {
    "keyboard": { "type": "static", "color": "#ffffff" },
    "argb:6":   { "type": "breathing", "colors": ["#ff2000"], "period": 5.0 }
  }
}
```

Override keys are `keyboard`, `mouse`, `mousepad`, `case`, `argb`, `motherboard`,
`case:1`-`case:4`, `argb:1`-`argb:6`, `motherboard:0` (onboard LEDs) and
`motherboard:1` onwards (ARGB headers).

`paint` sets single LEDs on top of the effect, per device id, row by row in the
same order as the `preview` in `/api/status`; `null` leaves an LED to the
effect:

```json
"paint": {
  "keyboard": [[], [null, null, null, null, "#ff2040"]],
  "mousepad": [["#ffffff"]]
}
```

All effects run in software on every device, so the
devices stay in sync. Nothing is written to device flash, so unplugging a device
returns it to its own default.

CLI shortcuts while the service runs: `openchroma status`,
`openchroma profile "Ocean"`, and `openchroma brightness 40`.

## Control API

The desktop app and the web UI are both clients of a small local HTTP API. It listens on `http://127.0.0.1:54240` only and answers only
requests whose `Host` is `127.0.0.1` or `localhost`. Requests that change
anything must send an `X-OpenChroma` header with any value. A web page on
another site can't add that header without a CORS preflight, and the API never
approves one.

| Method & path        | Body / result                                                                 |
|----------------------|-------------------------------------------------------------------------------|
| `GET /api/status`    | devices (connected, firmware, live LED colors), SDK sessions, active profile, brightness |
| `GET /api/config`    | full config (profiles, ARGB channels, motherboard headers, ...)               |
| `PUT /api/config`    | replace the full config; it is validated, saved, and applied immediately     |
| `POST /api/settings` | any of `{"active_profile": "...", "brightness": 0-100, "sdk_enabled": bool}` |
| `POST /api/identify` | `{"target": "argb:4"}` flashes a device or zone white for up to 15 s; `{"target": null}` stops |
| `POST /api/apps`     | `{"title": "...", "allowed": bool}` allows or blocks an app that has used the SDK |
| `POST /api/restart`  | `{"device": "argb"}` restarts a device's USB connection, like replugging it; `202` once queued, `404` if no such device is connected |
| `POST /api/fix`      | `{"problem": "sdk_dlls"}` puts OpenChroma's DLLs in System32/SysWOW64 (Razer's are backed up), `200` when done; `{"problem": "razer"}` stops and disables Razer's lighting stack with `razer-services.ps1`, `202` once started |
| `GET /api/update`    | `current`, `latest`, `available`, release `url`, `state` (`idle`, `checking`, `downloading`, `installing`), `checked_at`, `check_error`, `error`; looks up GitHub when the last check is over 6 h old |
| `POST /api/update`   | downloads, verifies and installs the latest release, which restarts the service; `409` if none is newer or one is already running |

`GET /api/status` also reports each device's game canvas (`game`), whether its
USB connection is being restarted (`restarting`) and why the last restart
failed (`restart_error`), the apps that have used the SDK (`apps`), who
provides the system SDK DLLs (`sdk_dlls`), which competing software is
running (`conflicts`: `razer`, `armoury_crate`) and the current Identify target. It is cheap enough to poll several times a second for
live previews, which is what the app does.

## Reliability

These are the problems this project was built to fix:

- Every device has its own writer thread, so one stalled device doesn't freeze
  the others. Each device can take full frames at 55 fps or more.
- Devices are rescanned every 2 s. If a write fails, that device is dropped and
  reopened, which covers unplugging, USB resets, and sleep and resume.
- The full frame is re-sent every 5 s even if nothing changed. This restores
  lighting after a device resets itself.
- Some controllers can come up from a power loss stuck on their own colors
  while still accepting every command, which only a USB reconnect clears.
  Devices listed in `restart_at_startup` in the config (the app's Devices
  page) get their USB connection restarted when the service starts and when
  Windows wakes up, before they get any lighting. Any device can also be
  restarted by hand from that page.
- If another OpenChroma instance is already running, the new one refuses to
  start, so two instances never fight over the devices.
- Logs go to `%ProgramData%\OpenChroma\openchroma.log`.
