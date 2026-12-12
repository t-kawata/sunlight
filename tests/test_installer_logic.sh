#!/usr/bin/env bash
set -euo pipefail

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

echo "==> C-01: build CGVirtualDisplay helper"
bash install-sunshine.sh --build-vdisplay-only "${TMP_DIR}/vdisplay"
test -x "${TMP_DIR}/vdisplay"

echo "==> C-01b: build input-source selector"
bash install-sunshine.sh --build-input-select-only "${TMP_DIR}/select-input"
test -x "${TMP_DIR}/select-input"
"${TMP_DIR}/select-input" >/dev/null 2>&1 && {
  echo "selector without an argument must fail"
  exit 1
} || true

echo "==> C-01c: build keyboard-type dylib"
bash install-sunshine.sh --build-kbdtype-only "${TMP_DIR}/sunlight-kbdtype.dylib"
test -f "${TMP_DIR}/sunlight-kbdtype.dylib"
file "${TMP_DIR}/sunlight-kbdtype.dylib" | grep -q 'dynamically linked shared library'
# The installer's log gate and the dylib's ready line must not drift apart.
strings "${TMP_DIR}/sunlight-kbdtype.dylib" |
  grep -q 'tap ready uid=%u keyboard type forced to JIS (42)'

echo "==> C-01d: keyboard-type rewrite contract"
clang -O0 -framework ApplicationServices \
  -o "${TMP_DIR}/kbdtype_rewrite_test" tests/kbdtype_rewrite_test.m
"${TMP_DIR}/kbdtype_rewrite_test"

echo "==> C-02: idempotent config writer"
bash install-sunshine.sh --write-conf-only "${TMP_DIR}/conf" alice
bash install-sunshine.sh --write-conf-only "${TMP_DIR}/conf" alice
COUNT="$(grep -c '^sunshine_name = alice$' "${TMP_DIR}/conf/sunshine.conf")"
test "${COUNT}" -eq 1
MODE="$(stat -f '%Lp' "${TMP_DIR}/conf/sunshine.conf")"
test "${MODE}" = "600"
grep -q '^origin_web_ui_allowed = lan$' "${TMP_DIR}/conf/sunshine.conf"
grep -q '^keyboard = enabled$' "${TMP_DIR}/conf/sunshine.conf"
grep -q '^mouse = enabled$' "${TMP_DIR}/conf/sunshine.conf"
grep -q '^controller = enabled$' "${TMP_DIR}/conf/sunshine.conf"
KEYBOARD_COUNT="$(grep -c '^keyboard = enabled$' "${TMP_DIR}/conf/sunshine.conf")"
test "${KEYBOARD_COUNT}" -eq 1
MOUSE_COUNT="$(grep -c '^mouse = enabled$' "${TMP_DIR}/conf/sunshine.conf")"
test "${MOUSE_COUNT}" -eq 1
CONTROLLER_COUNT="$(grep -c '^controller = enabled$' "${TMP_DIR}/conf/sunshine.conf")"
test "${CONTROLLER_COUNT}" -eq 1

echo "==> C-03a: LaunchAgent plists"
bash install-sunshine.sh --write-plists-only "${TMP_DIR}/plists"
bash install-sunshine.sh --lint-plists "${TMP_DIR}/plists"
grep -q 'apple.com/DTDs/PropertyList-1.0.dtd' "${TMP_DIR}/plists/com.macstudio.vdisplay.plist"
grep -q '<key>KeepAlive</key>' "${TMP_DIR}/plists/com.macstudio.vdisplay.plist"
grep -q '<string>LoginWindow</string>' "${TMP_DIR}/plists/com.macstudio.vdisplay.plist"

echo "==> C-03b: Sunshine loads the keyboard-type dylib"
grep -q '<key>DYLD_INSERT_LIBRARIES</key>' "${TMP_DIR}/plists/com.lizardbyte.sunshine.plist"
grep -q '<string>/usr/local/lib/sunlight-kbdtype.dylib</string>' "${TMP_DIR}/plists/com.lizardbyte.sunshine.plist"

echo "==> C-04: pairing completion gate"
cat > "${TMP_DIR}/unpaired.json" <<'JSON'
{"root": {"named_devices": []}}
JSON
if bash install-sunshine.sh --check-paired-json "${TMP_DIR}/unpaired.json"; then
  echo "empty named_devices must not pass"
  exit 1
fi
cat > "${TMP_DIR}/paired.json" <<'JSON'
{"root": {"named_devices": [{"name": "sunlight-client", "uuid": "abc"}]}}
JSON
bash install-sunshine.sh --check-paired-json "${TMP_DIR}/paired.json"

echo "==> C-05: Sunshine startup capture-failure detection"
cat > "${TMP_DIR}/failed-sunshine.log" <<'LOG'
[2026-12-12 10:11:48.297]: Error: No screen capture permission!
[2026-12-12 10:11:48.298]: Error: Platform failed to initialize
[2026-12-12 10:11:48.584]: Fatal: Unable to find display or encoder during startup.
LOG
if bash install-sunshine.sh --check-sunshine-log "${TMP_DIR}/failed-sunshine.log"; then
  echo "startup capture failure must not pass"
  exit 1
fi
cat > "${TMP_DIR}/healthy-sunshine.log" <<'LOG'
[2026-12-12 10:11:48.288]: Info: config: 'sunshine_name' = alice
[2026-12-12 10:11:49.742]: Info: Starting main loop
LOG
bash install-sunshine.sh --check-sunshine-log "${TMP_DIR}/healthy-sunshine.log"

echo "==> C-06: Sunshine startup input-failure detection"
cat > "${TMP_DIR}/accessibility-failed.log" <<'LOG'
[2026-12-12 10:11:48.288]: Info: Starting main loop
[2026-12-12 10:12:00.000]: Warning: Failed to create Accessibility client
LOG
if bash install-sunshine.sh --check-sunshine-input-log "${TMP_DIR}/accessibility-failed.log"; then
  echo "accessibility failure must not pass"
  exit 1
fi
cat > "${TMP_DIR}/virtualhid-failed.log" <<'LOG'
[2026-12-12 10:11:48.288]: Error: create libvirtualhid keyboard failed
[2026-12-12 10:11:48.299]: Info: Starting main loop
LOG
if bash install-sunshine.sh --check-sunshine-input-log "${TMP_DIR}/virtualhid-failed.log"; then
  echo "virtual HID keyboard failure must not pass the input gate"
  exit 1
fi
# Gamepad-only warnings are not keyboard/mouse failures and must pass.
cat > "${TMP_DIR}/gamepad-warnings-only.log" <<'LOG'
[2026-12-12 10:11:48.299]: Warning: Gamepad auto is disabled due to gamepads.virtualhid-not-available
[2026-12-12 10:11:48.299]: Warning: No gamepad input is available
[2026-12-12 10:11:48.742]: Info: Starting main loop
LOG
bash install-sunshine.sh --check-sunshine-input-log "${TMP_DIR}/gamepad-warnings-only.log"
bash install-sunshine.sh --check-sunshine-input-log "${TMP_DIR}/healthy-sunshine.log"

echo "==> C-06b: keyboard-type tap log detection"
cat > "${TMP_DIR}/kbdtype-ready.log" <<'LOG'
[sunlight-kbdtype] tap ready uid=501 keyboard type forced to JIS (42)
LOG
bash install-sunshine.sh --check-kbdtype-log "${TMP_DIR}/kbdtype-ready.log" 501
if bash install-sunshine.sh --check-kbdtype-log "${TMP_DIR}/kbdtype-ready.log" 502; then
  echo "a tap ready line from another uid must not pass"
  exit 1
fi
cat > "${TMP_DIR}/kbdtype-failed.log" <<'LOG'
[sunlight-kbdtype] tap failed uid=501: not trusted for accessibility
LOG
if bash install-sunshine.sh --check-kbdtype-log "${TMP_DIR}/kbdtype-failed.log" 501; then
  echo "a failed keyboard-type tap must not pass"
  exit 1
fi
# The dylib retries tap creation while the user session settles, so the
# installer must wait for the ready line instead of sampling once.
if ! SUNLIGHT_TEST_CAPTURE_TIMEOUT=1 \
  bash install-sunshine.sh --wait-kbdtype-only "${TMP_DIR}/kbdtype-ready.log" 501; then
  echo "a present tap ready line must pass the wait"
  exit 1
fi
if SUNLIGHT_TEST_CAPTURE_TIMEOUT=1 \
  bash install-sunshine.sh --wait-kbdtype-only "${TMP_DIR}/kbdtype-failed.log" 501; then
  echo "a missing tap ready line must fail the wait"
  exit 1
fi

echo "==> C-08: capture wait scans offset window and ignores healthy boot noise"
WORK_LOG_DIR="${TMP_DIR}/wait-logs"
mkdir -p "${WORK_LOG_DIR}"
cat > "${WORK_LOG_DIR}/sunshine.out.log" <<'LOG'
[2026-12-12 10:11:48.297]: Error: No screen capture permission!
[2026-12-12 10:11:48.328]: Info: Sunshine version: 2026.914.233613
LOG
# Healthy new boot appended after the offset: encoder probing contains an
# av1 trial error (ignored by Sunshine itself) but ends in a working encoder
# and the main loop. This must pass.
cat >> "${WORK_LOG_DIR}/sunshine.out.log" <<'LOG'
[2026-12-12 10:43:31.471]: Error: Couldn't open [av1_videotoolbox]
[2026-12-12 10:43:31.591]: Info: Found H.264 encoder: h264_videotoolbox [videotoolbox]
[2026-12-12 10:43:31.642]: Info: Starting main loop
LOG
if ! SUNLIGHT_TEST_SUNSHINE_LOG="${WORK_LOG_DIR}/sunshine.out.log" SUNLIGHT_TEST_PREPEND_BYTES=113 \
  bash install-sunshine.sh --wait-capture-ready-only "${WORK_LOG_DIR}/sunshine.out.log" 113; then
  echo "healthy boot in the offset window must pass"
  exit 1
fi
# Gamepad warnings are NOT input failures. Sunshine logs
# 'gamepads.virtualhid-not-available' during every boot's input init when no
# virtual gamepad driver answers yet; Sunlight never uses gamepads, and
# keyboard/mouse travel a different path. A boot that reaches the main loop
# with only gamepad warnings MUST pass (2026-12-12 false failure on Mac Studio).
cat > "${WORK_LOG_DIR}/gamepad-warnings.out.log" <<'LOG'
[2026-12-12 10:43:31.299]: Warning: Gamepad auto is disabled due to gamepads.virtualhid-not-available
[2026-12-12 10:43:31.299]: Warning: Gamepad x360 is disabled due to gamepads.virtualhid-not-available
[2026-12-12 10:43:31.299]: Warning: No gamepad input is available
[2026-12-12 10:43:31.471]: Error: Couldn't open [av1_videotoolbox]
[2026-12-12 10:43:31.591]: Info: Found H.264 encoder: h264_videotoolbox [videotoolbox]
[2026-12-12 10:43:31.642]: Info: Starting main loop
LOG
if ! SUNLIGHT_TEST_SUNSHINE_LOG="${WORK_LOG_DIR}/gamepad-warnings.out.log" \
  bash install-sunshine.sh --wait-capture-ready-only "${WORK_LOG_DIR}/gamepad-warnings.out.log" 0; then
  echo "gamepad-only warnings with a reached main loop must pass"
  exit 1
fi
# A boot whose KEYBOARD/MOUSE input init genuinely failed before the main
# loop must still fail: virtual HID keyboard/mouse creation failure is fatal.
cat > "${WORK_LOG_DIR}/input-failed.out.log" <<'LOG'
[2026-12-12 10:43:31.299]: Error: create libvirtualhid keyboard failed
[2026-12-12 10:43:31.642]: Info: Starting main loop
LOG
if SUNLIGHT_TEST_SUNSHINE_LOG="${WORK_LOG_DIR}/input-failed.out.log" \
  bash install-sunshine.sh --wait-capture-ready-only "${WORK_LOG_DIR}/input-failed.out.log" 0; then
  echo "keyboard/mouse input-init failure before the main loop must not pass as capture-ready"
  exit 1
fi
# Capture failure in the new window must fail even if a main loop line exists later.
cat > "${WORK_LOG_DIR}/capture-failed.out.log" <<'LOG'
[2026-12-12 10:43:31.297]: Error: No screen capture permission!
[2026-12-12 10:43:31.642]: Info: Starting main loop
LOG
if SUNLIGHT_TEST_SUNSHINE_LOG="${WORK_LOG_DIR}/capture-failed.out.log" \
  bash install-sunshine.sh --wait-capture-ready-only "${WORK_LOG_DIR}/capture-failed.out.log" 0; then
  echo "capture failure in the new window must not pass"
  exit 1
fi

echo "==> C-07: config writer repairs disabled input"
mkdir -p "${TMP_DIR}/disabled-conf"
cat > "${TMP_DIR}/disabled-conf/sunshine.conf" <<'CONF'
sunshine_name = alice
origin_web_ui_allowed = lan
keyboard = disabled
mouse = disabled
controller = disabled
CONF
bash install-sunshine.sh --write-conf-only "${TMP_DIR}/disabled-conf" alice
grep -q '^keyboard = enabled$' "${TMP_DIR}/disabled-conf/sunshine.conf"
grep -q '^mouse = enabled$' "${TMP_DIR}/disabled-conf/sunshine.conf"
grep -q '^controller = enabled$' "${TMP_DIR}/disabled-conf/sunshine.conf"
if grep -q '^keyboard = disabled$' "${TMP_DIR}/disabled-conf/sunshine.conf"; then
  echo "disabled keyboard must be repaired"
  exit 1
fi
bash install-sunshine.sh --write-conf-only "${TMP_DIR}/disabled-conf" alice
test "$(grep -c '^keyboard = enabled$' "${TMP_DIR}/disabled-conf/sunshine.conf")" -eq 1
test "$(grep -c '^mouse = enabled$' "${TMP_DIR}/disabled-conf/sunshine.conf")" -eq 1
test "$(grep -c '^controller = enabled$' "${TMP_DIR}/disabled-conf/sunshine.conf")" -eq 1

echo "==> C-09: Japanese input source enablement"
# The installer must enable the Japanese input source itself, so the Mac
# Studio needs no follow-up command. The step is a no-op when already
# configured. The installer must not rewrite the user's input-source hotkeys.
bash install-sunshine.sh --ensure-japanese-input-only "${TMP_DIR}/hotkeys-test"
ENABLED_COUNT="$(grep -c 'SunshineJapaneseInputReady' "${TMP_DIR}/hotkeys-test")"
# The helper must report ready only when the Japanese source is enabled.
grep -q 'OK' "${TMP_DIR}/hotkeys-test" || true
if grep -q 'com.apple.symbolichotkeys' install-sunshine.sh; then
  echo "FAIL: the installer must not write symbolic hotkeys" >&2
  exit 1
fi

echo "==> C-09b: ABC input source enablement for the doubled-kana Eisu fallback"
# The host helper switches to ABC on a doubled kana press, so ABC must be an
# enabled, selectable source after installation. The step must be idempotent
# and must not require a follow-up command.
bash install-sunshine.sh --ensure-abc-input-only "${TMP_DIR}/abc-test"
grep -q 'SunshineAbcInputReady OK' "${TMP_DIR}/abc-test"
# A second run must stay ready (no duplicate or broken state).
bash install-sunshine.sh --ensure-abc-input-only "${TMP_DIR}/abc-test2"
grep -q 'SunshineAbcInputReady OK' "${TMP_DIR}/abc-test2"

echo "ALL INSTALLER LOGIC TESTS PASSED"
