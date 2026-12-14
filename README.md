# Sunlight

Sunlight streams a headless Mac Studio to a MacBook Pro through Sunshine and
Moonlight-compatible streaming.

## Quick Start

### 0. One-time prerequisites on each Mac

Skip this block if Xcode Command Line Tools and Homebrew are already installed.

```bash
xcode-select --install
/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
```

Wait for the Xcode installer to finish before continuing. The setup scripts
install their own Rust and build dependencies; this block only installs Xcode
Command Line Tools and Homebrew.

### 1. Mac Studio (server)

Open a terminal on the Mac Studio and run:

```bash
git clone https://github.com/t-kawata/sunlight.git
cd sunlight
sudo bash install-sunshine.sh
```

`sudo bash install-sunshine.sh` is the single entry point on the Mac Studio.
It installs Sunshine, the virtual display helper, the pinned `libvirtualhid`
input broker, the Sunshine configuration (including `keyboard = enabled` and
`mouse = enabled`), the Japanese input source, and the LaunchAgents, then
repairs and verifies the input broker itself. No follow-up command on the Mac
Studio is needed. It then pauses for two things:

1. Confirm sunshine is enabled in both macOS Screen Recording and
   Accessibility lists in System Settings.
2. Leave the installer waiting at the Sunshine Web UI pairing prompt.

Leave this terminal open. The installer is waiting for the TCC and pairing
prompts below; closing it runs the script with SIGHUP and skips the final
state sync and restart. Rerun `sudo bash install-sunshine.sh` if it is closed
accidentally. **Do not reboot the Mac Studio yet.** The LaunchAgents start
immediately. A reboot is only needed later for the cold-boot acceptance check
after installation completes.

### 2. MacBook Pro (client)

On the MacBook Pro, open a terminal and run:

```bash
git clone https://github.com/t-kawata/sunlight.git
cd sunlight
bash setup-sunlight.sh
~/.local/bin/sunlight
```

`setup-sunlight.sh` installs the build tools, initializes the pinned
`vendor/moonlight-common-c` submodule, runs the tests, builds the release
client, and installs `~/.local/bin/sunlight`. **No separate `cargo
build` is needed.**

The client scans the local network and shows a host list. Select the Mac
Studio with Space and press Enter. It prints:

```text
Open https://<Mac-Studio-IP>:47990 and enter PIN <pin>
```

Open that URL, create or sign in to the Sunshine Web UI, enter the PIN, and
approve the pairing.

Wait for the server installer to print `Sunshine capture is ready.` and
`Sunshine input is ready.` before continuing. If the Web UI banner says
`No screen capture permission` or `Unable to find display or encoder`, do not
pair yet. Confirm `/opt/homebrew/bin/sunshine` is enabled in BOTH System
Settings lists: **Privacy & Security > Screen Recording** and **Privacy &
Security > Accessibility**. If it is missing from a list, click `+` and add
Sunshine from `/opt/homebrew/bin/sunshine`.

Screen Recording alone does not prove input works. Sunshine sends keyboard
and mouse events through the `VirtualHIDBroker` daemon; if that daemon stops,
the stream shows video while every mouse click and keypress is ignored. The
server installer starts and verifies that broker after the TCC restart and
again before it finishes, and writes `keyboard = enabled` and
`mouse = enabled` into the Sunshine configuration itself. You never run a
follow-up broker command on the Mac Studio; if the installer cannot verify
input, it stops and says so instead of declaring success.

Even when no keyboard is connected to the Mac Studio, the installer forces
the host keyboard type to JIS (type 42) for streamed input. It loads a small
helper into Sunshine that tags synthesized key events with the JIS layout, so
the client's physical JIS key positions produce JIS characters. Secure Input
windows (for example, password fields) are the only exception: macOS blocks
event taps there. The JIS ¥ key travels as a private F13 sentinel because
Moonlight's Windows VK space has no code for the real yen key; the helper
restores it, so Option+¥ types `\` and the `]` key still types `]`.

### 3. Finish the server installation

Return to the Mac Studio terminal and press Enter at the pairing prompt. The
installer syncs the paired state and completes.

The client connects and opens a stream window. The window is shown as a
regular window; it does not enter fullscreen automatically. Use the green
button in the title bar if you want fullscreen.

### If the Mac Studio is not discovered

Create a hosts file from the checked-in example and replace the IP:

```bash
cp hosts.example.json hosts.json
# edit hosts.json with the Mac Studio IP
~/.local/bin/sunlight --hosts hosts.json
```

The file is a JSON array:

```json
[
  { "ip": "192.168.1.20", "name": "Mac Studio" },
  { "ip": "192.168.1.21", "name": "Backup Studio" }
]
```

`ip` is required. `name` is optional. If `name` is omitted, the server hostname
or IP is used.

## Daily use

This section is for the second and later connections. Do not rerun the
Quick Start scripts.

### Start and connect

1. **Mac Studio: do nothing.** Sunshine and the virtual display start
   automatically as LaunchAgents when the Mac Studio boots or the user logs in.
   Keep the client on the same local network.
2. **MacBook Pro:** open a terminal and run:

   ```bash
   ~/.local/bin/sunlight
   ```

   If the Mac Studio is not discovered, use the hosts file instead:

   ```bash
   ~/.local/bin/sunlight --hosts hosts.json
   ```

3. Use the arrow keys and Space to select each Mac Studio, then press Enter.
   Each selected server opens in its own stream window.
4. Operate the Mac Studio normally with the keyboard and mouse. A two-finger
   horizontal swipe is sent to the host as Command+[ (back) or Command+]
   (forward), so it navigates browser history even though the host never sees
   a native trackpad gesture.

### Japanese keyboard

Moonlight streams key positions, so the host types with its own input
source. Keep both Macs on the same layout family (JIS with JIS, US with US).
`install-sunshine.sh` puts the Mac Studio on the Japanese source. The かな
key is forwarded as the Mac Studio's own kana key, so it switches the host
to Japanese input; type romaji and the host composes the kana.

The 英数 key has no equivalent in the Moonlight key protocol: the host's
input backend (libvirtualhid) does not map it, so it cannot be forwarded as
itself. Instead, press かな twice in quick succession (within 500 ms): the
first press switches the host to Japanese input, and the doubled press
selects ABC on the host, which is the Eisu fallback. `install-sunshine.sh`
enables both the Japanese and ABC sources on the Mac Studio, and
`setup-sunlight.sh` enables both on the MacBook Pro, so no extra setup is
needed. You can also choose ABC from the host's input-source menu in the
menu bar (move the pointer to the top edge to reveal the menu bar in
fullscreen).

### Switch spaces

- Swipe away from a Space to stop its stream and save bandwidth.
- Swipe back. The stream reconnects automatically after 500 ms.
- Close a stream window to disconnect that Mac Studio.

### Restart the MacBook Pro client

To end all streams, close every stream window, then press Ctrl+C in the
terminal that launched `sunlight`. To connect again, run
`~/.local/bin/sunlight` again.

### Stream quality

The defaults are 30 fps and 5 Mbps. Change them on the MacBook Pro with
`-f/--fps` and `-b/--bitrate`:

```bash
~/.local/bin/sunlight -f 60 -b 15
~/.local/bin/sunlight -f 20 -b 2
```

`-f` accepts 10-120 fps. `-b` accepts 1-50 Mbps and applies to every selected
host.

`-i` / `--idr-refresh-ms` controls how often the client asks the host for a
fresh keyframe (100-60000 ms, default 500). Shorter values repair a corrupted
picture sooner at the cost of more traffic; longer values save bandwidth but
leave corruption for longer:

```bash
~/.local/bin/sunlight -i 1500
~/.local/bin/sunlight --idr-refresh-ms 1500
```

`--verbose` enables per-event debug logs (every keyboard event and decoder
callback). Without it those diagnostics stay silent; routine warnings still
appear.

Practical ranges at 1920×1080:

| Use | Settings | Experience |
|---|---|---|
| Text-heavy work on a LAN | 30 fps / 15-20 Mbps | Crisp text; recommended for browsers and editors |
| Normal operation | 30 fps / 5 Mbps | Usable, but small text stays soft |
| Weak network | 20-30 fps / 2-3 Mbps | Readable, but text is soft |
| Viewing only | 10 fps / 1 Mbps | Usable, but controls feel delayed |
| Below 10 fps or 1 Mbps | Not recommended | Crushed text and IDR stalls |

If text looks permanently blurry, the bitrate is the cause, not the decoder:
H.264 does not refine a static screen the way VNC does. Raise `-b` first.

Lowering fps alone saves little bandwidth. On a weak network, lower `-b`
first and add a lower `-f` only when motion matters less than stability.

## Optional: local E2E test on one Mac

This is not needed for normal client/server use.

```bash
git clone https://github.com/t-kawata/sunlight.git
cd sunlight
bash setup-local-e2e.sh
```

The script prepares the client, Sunshine, `qtbase`, and the pinned
`libvirtualhid` broker, requests macOS permissions if needed, and runs the full
loopback E2E suite. It starts Sunshine only for the test and stops it on exit.
`setup-local-e2e.sh` does not daemonize Sunshine.

The virtual display is promoted to the macOS main display for the test so
injected mouse coordinates reach the target window. An app-only CoreGraphics
configuration restores the original layout when the helper exits.

## What you may be asked

The scripts handle everything else. Follow these prompts only when they appear:

- **macOS administrator password:** used by the server installer and by the
  `libvirtualhid` broker installation. It is not a Sunshine service password.
- **Screen Recording and Accessibility dialogs:** approve them. The installer
  restarts Sunshine and the input broker, then verifies capture and input
  itself. A banner that still says `No screen capture permission` means
  `/opt/homebrew/bin/sunshine` is not enabled in both System Settings lists,
  or it was added after Sunshine's first launch and has not been restarted
  yet. If the picture streams but mouse and keyboard do nothing, rerun
  `sudo bash install-sunshine.sh` on the Mac Studio: it repairs the broker,
  re-enables keyboard and mouse input in the configuration, restarts Sunshine,
  and re-verifies. If macOS says a restart is required, restart the terminal
  and run the same command again.
- **Sunshine Web UI pairing:** enter the PIN printed by the client, approve it,
  then press Enter in the server installer.
- **Homebrew or Xcode Command Line Tools missing:** the scripts stop and print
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
keyboard and mouse path used by Sunlight does not require that license, but
it does require the broker daemon to be running. A stopped broker leaves a
perfect video stream with completely dead input; a stopped broker is not a
license problem.

## Troubleshooting: video works, input does not

Video without input means the `VirtualHIDBroker` daemon is stopped, Sunshine
was never granted Accessibility, or keyboard/mouse input is disabled in the
Sunshine configuration. On the Mac Studio, the only repair command is the
installer itself:

```bash
sudo bash install-sunshine.sh
```

It installs or restarts the broker, writes `keyboard = enabled` and
`mouse = enabled` into both Sunshine configuration trees, restarts Sunshine,
and verifies capture and input. It prints `Sunshine input is ready.` only
after the broker is running and Sunshine reports no input initialization
failure. No `--check` command, `launchctl` command, or Web UI Input toggle is
required; the installer owns all of them. The only human actions remain the
two macOS permission toggles and the PIN approval, both prompted by the
script.

If the picture is stretched, the client now letterboxes the stream to keep
its aspect ratio. If text stays soft, the stream is bandwidth-limited rather
than broken: raise the bitrate (`-b 15` or `-b 20` on a LAN). Sunshine's
macOS encoder never emits a keyframe on its own, so the client requests one
every 2.5 seconds; that refresh is what lets a static desktop sharpen again
and is what makes a corrupted picture repair itself quickly.
After a decode error the client asks for a fresh keyframe immediately and
drops the broken frames, so block corruption repairs itself instead of
persisting until the next reconnection.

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
- **MacBook Pro:** `sunlight` discovers hosts with mDNS or a hosts JSON,
  pairs through the five GameStream phases, and opens one stream window per
  selected host.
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

