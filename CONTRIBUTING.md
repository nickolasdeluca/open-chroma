# Contributing to OpenChroma

[AGENTS.md](AGENTS.md) has the rules every change follows (safety,
compatibility, commit messages). This page covers building and releasing.

## Building

You need Rust (MSVC toolchain). From PowerShell:

```powershell
.\scripts\build.ps1
```

This puts `openchroma.exe`, `openchromad.exe`, `openchroma-app.exe`,
`RzChromaSDK64.dll` and `RzChromaSDK.dll` in `dist\`. Keep them together; the
CLI looks for the other files next to itself.

The build cache in `target\` grows to several gigabytes. Once `dist\` is
built, you can delete it with:

```powershell
.\scripts\clean.ps1
```

The next build then compiles everything again from scratch.

## Running a build in place of Synapse

Synapse and OpenChroma both write to the same devices, and Razer's SDK service
holds port 54235, so Razer's lighting stack needs to be stopped.

1. Check that OpenChroma sees everything. This is read-only:
   ```
   dist\openchroma devices
   ```
2. Stop Razer's lighting stack from an **elevated** PowerShell. `stop` lasts until
   reboot. `disable` keeps it off. `restore` undoes either one.
   ```powershell
   .\scripts\razer-services.ps1 stop
   ```
3. Install the OpenChroma service from an **elevated** terminal:
   ```
   dist\openchroma service install
   ```
4. Open **OpenChroma** from the Start menu.

The service is named **OpenChroma** ("OpenChroma Lighting Service" in
`services.msc`). The installer does the following:

- copies the binaries to `C:\Program Files\OpenChroma`
- registers the service to start at boot as LocalSystem, and to restart
  automatically if it fails
- lets signed-in users start and stop it without admin rights
  (`openchroma service start|stop`)
- puts OpenChroma's SDK DLLs in System32/SysWOW64, unless Razer's DLLs are
  still there
- adds an **OpenChroma** shortcut for the desktop app to the Start menu

Run `service install` again after rebuilding to update the service. It stops
the service, replaces the files and starts it again. `openchroma service
uninstall` removes the service and keeps your config.

On first start, OpenChroma imports the ARGB controller's channel layout (LED
counts, fan groups, names) from Synapse's logs, because the controller can't
report it.

You can also run OpenChroma without the service. `openchroma run` runs it in a
console, and `openchroma autostart on` starts it when you sign in.

## Development

```
cargo test --workspace
cargo run -p razer-hid --example probe          # read-only firmware/serial/effect query
cargo run -p razer-hid --example bench          # frame throughput (changes lights)
cargo run -p rzchromasdk --example smoke -- <path to DLL>   # LoadLibrary test against a running service
```

To test the REST API while Razer's service still owns 54235, set
`OPENCHROMA_SDK_PORT` to another port before starting the service.

For screenshots of the app, `OPENCHROMA_APP_PAGE` (0-5) opens a page and
`OPENCHROMA_APP_SIZE` (for example `1280x820`) sets the window size.

## Adding a device

Device protocol details (matrix sizes, transaction ids, which HID interface takes
commands) come from [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB) and
[OpenRazer](https://github.com/openrazer/openrazer). To add a device, append an
entry to `crates/razer-hid/src/devices.rs` (or `crates/asus-aura/src/lib.rs`)
and a layout in `crates/openchroma/src/layout.rs`.

## Releases

`.github/workflows/release.yml` builds, lints and tests every push and pull
request. When a push to `main` contains releasable commits, it also tags
`vX.Y.Z` and publishes a GitHub release. The release contains:

- `OpenChroma-X.Y.Z-windows-x64.zip`: the binaries, `razer-services.ps1` and
  the license texts
- `OpenChroma-X.Y.Z-setup.exe`: the Windows installer, built with Inno Setup
  from `scripts/openchroma.iss`
- `install.ps1`
- `SHA256SUMS.txt`

The version comes from the Conventional Commits since the last tag
(`scripts/release-version.sh`):

| Commits since the last release | Next version |
|---|---|
| a breaking change (`feat!:` or a `BREAKING CHANGE:` footer) | major; minor while below 1.0 |
| at least one `feat` | minor |
| `fix` or `perf` | patch |
| only `docs`, `chore`, `ci`, `refactor`, `test`, `build` | no release |

The first release uses the version in `Cargo.toml`. To jump to a specific
version, raise it in `Cargo.toml`; a higher manual version always wins. CI
stamps the release version into the binaries, and `Cargo.toml` itself isn't
changed by releases.
