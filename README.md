# Sunlight

Sunlight streams a headless Mac Studio to a MacBook Pro through Sunshine and
Moonlight-compatible streaming.

## Quick start

Run the script for the machine you are on. No other setup steps are required.

| Machine | Command |
|---|---|
| MacBook Pro client | `bash setup-sunlight.sh` |
| Mac Studio server | `sudo bash install-sunshine.sh` |
| This Mac, local E2E test | `bash setup-local-e2e.sh` |

The scripts are idempotent. Re-run the same command to repair or verify an
installation.

### MacBook Pro client

```bash
bash setup-sunlight.sh
```

The script installs the build tools, initializes the pinned
`vendor/moonlight-common-c` submodule, runs formatting, clippy, all tests, the
installer tests, builds the release client, installs
`~/.local/bin/sunlight-client`, and creates the client identity directory. It
does not install Sunshine, does not use sudo, and does not create launchd jobs.

### Mac Studio server

```bash
sudo bash install-sunshine.sh
```

The script installs Homebrew Sunshine, the virtual display helper, the pinned
`libvirtualhid` input broker, Sunshine configuration, and the LaunchAgents. It
prompts for the macOS permission and PIN pairing steps. It does not daemonize
Sunshine on a client Mac.

### This Mac: local E2E

```bash
bash setup-local-e2e.sh
```

The script verifies the client, installs Sunshine and `qtbase` if missing,
ensures the pinned `libvirtualhid` input broker is installed and running,
requests the macOS permissions if needed, and then runs the full loopback E2E
suite. If the client is not built yet, it runs `setup-sunlight.sh` first. It
starts Sunshine only for the duration of the test and stops it on exit.
`setup-local-e2e.sh` does not daemonize Sunshine.

The virtual display is promoted to the macOS main display for the test so
injected mouse coordinates reach the target window. An app-only CoreGraphics
configuration restores the original layout when the helper exits.

## What you may be asked

The scripts handle everything else. Follow these prompts only when they appear:

- **macOS administrator password:** asked once by the server installer or by
  the local E2E broker installation. The password is for `libvirtualhid`, not
  for Sunshine.
- **Screen Recording and Accessibility dialogs:** approve them. If macOS says a
  restart is required, restart the terminal and run the same command again.
- **Sunshine Web UI pairing:** complete the PIN pairing in the browser, then
  press Enter in the server installer.
- **Homebrew or Xcode Command Line Tools missing:** the script stops and prints
  the one install command to run. Run it, then rerun the same script.

No manual DMG download, System Settings navigation, launchd commands, or
Sunshine service setup is required. If permissions need to be re-requested,
run:

```bash
bash setup-local-e2e.sh --request-tcc
```

## What the scripts install

- The client setup installs Rust, Xcode Command Line Tools, Homebrew, `cmake`,
  `openssl@3`, and `pkg-config`, builds the release client, and runs the tests.
- The server setup installs Sunshine, the virtual display helper, Sunshine
  LaunchAgents, and LizardByte's `libvirtualhid` broker.
- The local E2E setup installs Sunshine, `qtbase`, and the same broker, then
  runs the test suite.

The broker is acquired from a pinned release, not from a local path:

- Version: `v2026.1209.17.19`
- URL: `https://github.com/LizardByte/libvirtualhid/releases/download/v2026.1209.17.19/libvirtualhid-macOS-universal.dmg`
- SHA-256: `ca7c5afecdc3109756376db3d980408d5c6ea7426ed8fa7be15f9d94441fc16e`

The bundle is cached under `~/Library/Caches/sunlight`, verified with SHA-256,
and mounted read-only. To prefetch or audit it without installing:

```bash
bash setup-local-e2e.sh --download-only
```

The `libvirtualhid` machine license is required for virtual gamepads. The
keyboard and mouse path used by Sunlight does not require that license.

## Manual build and test

For development only. Normal setup uses the scripts above.

```bash
git submodule update --init --recursive
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
bash tests/test_installer_logic.sh
cargo build --release --locked
```

The real loopback E2E test is marked `#[ignore]` because it needs the local
Sunshine, virtual display, broker, and TCC state:

```bash
cargo test --test e2e_contract -- --ignored
```

## Architecture

- **Mac Studio:** Sunshine plus a checked-in CGVirtualDisplay helper.
- **MacBook Pro:** `sunlight-client` discovers hosts with mDNS or a hosts JSON,
  pairs through the five GameStream phases, and opens one native fullscreen
  Space per selected host.
- **Occlusion:** a swiped-away Space stops `LiStopConnection`; returning starts
  a 500 ms retry loop.

The E2E harness owns every process it starts. It kills the restarted Sunshine
instance through a PID file and matches only test config paths under
`/tmp/sunlight-e2e.*`, never a production Sunshine process. TCC consent cannot
be granted programmatically because SIP protects the TCC database; the script
requests the system dialogs, detects the result, and waits.

## Cold-boot acceptance (C-03b)

LoginWindow (uid 0) ScreenCaptureKit and Accessibility are macOS TCC gates.
They cannot be claimed green by a unit test:

1. Reboot a Mac Studio with no monitor or keyboard attached.
2. Connect from the MacBook Pro before login.
3. Pass when the login screen streams, login completes, and the client recovers
   within the 500 ms retry loop.
4. If the OS denies uid-0 capture, deploy MDM PPPC for Screen Recording and
   Accessibility, or enable Automatic Login.

## Daily use

mDNS discovery works without a file:

```bash
~/.local/bin/sunlight-client
```

To pin specific servers or give them labels, create `hosts.example.json` (or any
path) as a JSON array:

```json
[
  { "ip": "192.168.1.20", "name": "Mac Studio" },
  { "ip": "192.168.1.21", "name": "Backup Studio" }
]
```

`ip` is required. `name` is optional; when omitted, the server hostname is used,
and if that is also empty, the IP is used. Then run:

```bash
~/.local/bin/sunlight-client --hosts hosts.example.json
```

A checked-in example is available at `hosts.example.json`. Replace the example
IPs with the Mac Studio addresses. Use the arrow keys and Space to select hosts,
press Enter, and navigate the native Spaces with a three-finger horizontal
swipe.
