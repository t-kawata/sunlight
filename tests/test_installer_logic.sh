#!/usr/bin/env bash
set -euo pipefail

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

echo "==> C-01: build CGVirtualDisplay helper"
bash install-sunshine.sh --build-vdisplay-only "${TMP_DIR}/vdisplay"
test -x "${TMP_DIR}/vdisplay"

echo "==> C-02: idempotent config writer"
bash install-sunshine.sh --write-conf-only "${TMP_DIR}/conf" alice
bash install-sunshine.sh --write-conf-only "${TMP_DIR}/conf" alice
COUNT="$(grep -c '^sunshine_name = alice$' "${TMP_DIR}/conf/sunshine.conf")"
test "${COUNT}" -eq 1
MODE="$(stat -f '%Lp' "${TMP_DIR}/conf/sunshine.conf")"
test "${MODE}" = "600"
grep -q '^origin_web_ui_allowed = lan$' "${TMP_DIR}/conf/sunshine.conf"

echo "==> C-03a: LaunchAgent plists"
bash install-sunshine.sh --write-plists-only "${TMP_DIR}/plists"
bash install-sunshine.sh --lint-plists "${TMP_DIR}/plists"
grep -q 'apple.com/DTDs/PropertyList-1.0.dtd' "${TMP_DIR}/plists/com.macstudio.vdisplay.plist"
grep -q '<key>KeepAlive</key>' "${TMP_DIR}/plists/com.macstudio.vdisplay.plist"
grep -q '<string>LoginWindow</string>' "${TMP_DIR}/plists/com.macstudio.vdisplay.plist"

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

echo "ALL INSTALLER LOGIC TESTS PASSED"
