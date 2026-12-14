# OpenChroma

OpenChroma's goal is to bring Chroma to every RGB ecosystem, whatever the brand:
one app for all your lighting, with Chroma-enabled games driving every light.

Today it runs on Windows and integrates Razer devices and ASUS Aura
motherboards, and other brands are the next step. It replaces Razer Synapse's
lighting and the Razer Chroma SDK service, talks to Razer devices directly over
USB HID, runs your own lighting profiles when you're not gaming, and lets
Chroma-enabled games take over the lights. ASUS Aura motherboard lighting is
driven the same way, with no Armoury Crate or OpenRGB needed.

## Install

1. Download **OpenChroma-x.y.z-setup.exe** from the
   [latest release](https://github.com/nickolasdeluca/open-chroma/releases/latest)
   and run it. The setup isn't code-signed yet, so Windows SmartScreen may
   say the publisher is unknown: choose **More info**, then **Run anyway**.
2. If Razer Synapse is installed, leave **Stop and disable Razer's Chroma SDK
   services** checked. Razer's services and OpenChroma can't share your
   devices.
3. Open **OpenChroma** from the Start menu. If anything still stands in the
   way of your lights or games, the app says so and its **Setup check** page
   fixes most of it with one click.

Running the setup again updates OpenChroma. To remove it, use **Settings >
Apps > Installed apps**. Your profiles and settings in
`%ProgramData%\OpenChroma` are kept on update and uninstall.

<details>
<summary>Prefer PowerShell?</summary>

This installs or updates the same way. It asks for administrator rights,
downloads the latest release, checks its SHA-256 and asks whether to stop
Razer's Chroma SDK services:

```powershell
irm https://ndworks.dev/openchroma/install.ps1 | iex
```

For a specific version, or to uninstall:

```powershell
& ([scriptblock]::Create((irm https://ndworks.dev/openchroma/install.ps1))) -Version 0.2.0
& ([scriptblock]::Create((irm https://ndworks.dev/openchroma/install.ps1))) -Uninstall
```

</details>

### Updates

While the desktop app is open, the service checks GitHub for a newer release
(at most every six hours) and the app shows an **Update now** button in the
sidebar when there is one. Nothing updates unless you click it. The service
then downloads the release, checks its SHA-256 against the release's
`SHA256SUMS.txt`, and installs it the same way the installer does, without a
UAC prompt. Your lights blink once while the service restarts, and the app
restarts itself on the new version.

## Supported devices

OpenChroma aims to support every RGB brand. These are the devices it supports
today.

Verified on real hardware:

| PID    | Device                                  | LEDs                        |
|--------|-----------------------------------------|-----------------------------|
| 0x0221 | Razer BlackWidow Chroma V2              | 6 × 22 matrix               |
| 0x0099 | Razer Basilisk V3                       | logo, scroll wheel, 9 underglow |
| 0x0C02 | Razer Goliathus Chroma Extended         | 1 zone                      |
| 0x0F13 | Lian Li O11 Dynamic Razer Edition       | 4 strips × 16               |
| 0x0F1F | Razer Chroma Addressable RGB Controller | 6 channels × up to 80       |

ASUS motherboards with the Aura USB controller (vendor 0x0B05):

| PID    | Board                   | LEDs                                          |
|--------|-------------------------|-----------------------------------------------|
| 0x18F3 | ROG Crosshair VIII Hero | 8 onboard (incl. 2 × 12 V), 2 ARGB × up to 120 |

The board reports how many LEDs and headers it has, but not what is plugged
into the ARGB headers. Set each header's LED count in the web UI at
`http://127.0.0.1:54240/`. Boards that drive their LEDs over SMBus (most from
before 2018) aren't supported. Armoury
Crate's lighting service can still take the board back; if the lights stop
following OpenChroma, stop it (OpenChroma never does that for you; the app's
Setup check tells you when it is running).

Is your device missing? [Open an issue](https://github.com/nickolasdeluca/open-chroma/issues)
with its name; support for more brands is the project's goal.

## The app

Open **OpenChroma** from the Start menu. It has these pages:

- **Lighting:** a live preview of every LED, plus your profiles, brightness, and
  whether games can take over.
- **Profile editor:** choose the effect, its colors, speed and direction,
  give any device or ARGB channel its own effect, and paint single lights (or
  fill a whole device) with a color that stays put while the effect runs.
- **ARGB channels:** set the LED count or the fan layout for each port, choose
  the game zone it shows in games, use Identify to flash a port white, and
  remove a port you no longer use.
- **Games:** see the game in control, choose which part of a game's lighting
  each device copies, check that games can reach OpenChroma, and allow or
  block each app that has used Chroma.
- **Devices:** restart a device's USB connection, now or whenever Windows
  starts.
- **Setup check:** everything that keeps your lights or games from working,
  such as Razer's services still running, Razer's SDK DLLs or ARGB ports
  with no LEDs set, with a button that fixes most of them.

The app only talks to the background service, so your lights keep running
when it's closed. If the service isn't running, the app offers to start it.
The app runs without a GPU driver or WebView2, including in VMs and over
Remote Desktop.

## Games

Games made for Razer Chroma light up your devices through OpenChroma:

- **Web, Unity and many newer games** connect over the network to Chroma's
  local port. They work as soon as Razer's services are stopped.
- **Native games** load Razer's `RzChromaSDK64.dll` or `RzChromaSDK.dll`.
  The installer puts OpenChroma's versions in their place, unless Razer's
  are still there. Then the **Setup check** offers to swap them; Razer's are
  backed up. A Synapse update may put Razer's back, and the Setup check will
  show it.

A game lights only what it knows about: its keyboard lighting goes to your
keyboard, its case and fan lighting to your fans, and so on. Everything the
game doesn't light keeps showing your profile, and your profile comes back
when the game closes. On the **Games** page you can choose what each device
copies, keep a device on your profile, or block a game from the lights.

## Troubleshooting

Start with the app's **Setup check** page. Beyond what it checks:

- **The colors keep switching back to Razer's.** Razer Synapse is still
  running. Quit it from the tray, and let the Setup check stop its services.
- **A game doesn't light anything.** Make sure the game has its Razer Chroma
  option turned on, isn't blocked on the **Games** page, and isn't one of the
  games that only accept Razer's signed DLL (see below).
- **Fans or strips stay dark.** Set how many LEDs each port drives on the
  **ARGB channels** page. For motherboard headers, use the web UI at
  `http://127.0.0.1:54240/`.
- **The motherboard goes back to its own colors.** Armoury Crate's lighting
  service took it back. Stop or uninstall it.
- **A controller comes up stuck on its own colors after a power cut.** Turn
  on **At startup** for it on the **Devices** page.
- Still stuck? The log is in `%ProgramData%\OpenChroma\openchroma.log`.
  Attach it to an [issue](https://github.com/nickolasdeluca/open-chroma/issues).

## Known limitations

- **DLL signature checks.** Some games built on Razer's newer C++ SDK wrapper
  (`CChromaEditorLibrary`) check that `RzChromaSDK64.dll` is signed by Razer
  before loading it. They return `RZRESULT_DLL_INVALID_SIGNATURE`. Those games
  will reject OpenChroma's DLL, and no third-party DLL can get around that.
  Games that use the REST API or load the DLL directly aren't affected.
- Reactive effects (keys lighting up when pressed) are accepted but shown as
  "off". The service doesn't see your key presses.
- Only the HTTP REST endpoint is implemented. The HTTPS endpoint on
  `chromasdk.io:54236` isn't.
- Basilisk V3 underglow LED order and how game zones spread over your fans
  are best guesses. If something lights up in the wrong place, please open an issue.

## More

- [docs/advanced.md](docs/advanced.md): the command line, profiles in the
  config file, how game lighting maps to your devices, the control API.
- [CONTRIBUTING.md](CONTRIBUTING.md): building from source, adding devices,
  releases.

## License

GPL-2.0-or-later ([`LICENSE`](LICENSE)). The device tables are derived from
OpenRGB, which is GPL-2.0-or-later.

The desktop app (`crates/openchroma-app`) is GPL-3.0-or-later
([`crates/openchroma-app/LICENSE`](crates/openchroma-app/LICENSE)), because it
uses Slint under the GPLv3. It embeds the IBM Plex fonts, which are under the
SIL Open Font License (`crates/openchroma-app/ui/fonts/LICENSE.txt`).

OpenChroma is provided as is, without warranty of any kind, and you use it at
your own risk. It sends commands directly to your devices over USB; see the
licenses for the full disclaimer of warranty and limitation of liability.
OpenChroma is not affiliated with or endorsed by Razer or ASUS. Razer, Chroma
and ASUS Aura are trademarks of their respective owners.
