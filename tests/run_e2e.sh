#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
QT_PREFIX="$(brew --prefix qtbase 2>/dev/null || true)"
if [[ -z "${QT_PREFIX}" || ! -d "${QT_PREFIX}/share/qt/plugins" ]]; then
  echo "ERROR: qtbase is not installed. Run setup-local-e2e.sh first."
  exit 1
fi
export QT_PLUGIN_PATH="${QT_PLUGIN_PATH:-${QT_PREFIX}/share/qt/plugins}"
cd "${SCRIPT_DIR}"

WORK_DIR="$(mktemp -d /tmp/sunlight-e2e.XXXXXX)"
E2E_SUNSHINE_PATTERN="/tmp/sunlight-e2e.*/sunshine-conf/sunshine.conf"
VDISPLAY_PID=""
TARGET_PID=""
SUNSHINE_PID=""
SUNSHINE_CONF_DIR=""
SUNSHINE_RESTART_PID_FILE="${WORK_DIR}/sunshine-restart.pid"

cleanup() {
  [[ -n "${TARGET_PID}" ]] && kill "${TARGET_PID}" 2>/dev/null || true
  [[ -n "${SUNSHINE_PID}" ]] && kill "${SUNSHINE_PID}" 2>/dev/null || true
  if [[ -f "${SUNSHINE_RESTART_PID_FILE}" ]]; then
    kill "$(cat "${SUNSHINE_RESTART_PID_FILE}")" 2>/dev/null || true
  fi
  if [[ -n "${SUNSHINE_CONF_DIR}" ]]; then
    pkill -f "${SUNSHINE_CONF_DIR}/sunshine.conf" 2>/dev/null || true
  fi
  for _ in $(seq 1 10); do
    pkill -f "${E2E_SUNSHINE_PATTERN}" 2>/dev/null || true
    pkill -f '/tmp/sunlight-e2e.*/e2e_target' 2>/dev/null || true
    pkill -f '/tmp/sunlight-e2e.*/vdisplay' 2>/dev/null || true
    sleep 0.2
  done
  pkill -9 -f "${E2E_SUNSHINE_PATTERN}" 2>/dev/null || true
  [[ -n "${VDISPLAY_PID}" ]] && kill "${VDISPLAY_PID}" 2>/dev/null || true
  if [[ "${KEEP_E2E_WORKDIR:-0}" != "1" ]]; then
    rm -rf "${WORK_DIR}"
  else
    echo "Kept E2E work directory: ${WORK_DIR}"
  fi
}
trap cleanup EXIT

SUNSHINE_BIN="${SUNSHINE_BIN:-$(command -v sunshine || echo /opt/homebrew/bin/sunshine)}"
if [[ ! -x "${SUNSHINE_BIN}" ]]; then
  echo "ERROR: Sunshine is not installed. Install LizardByte/homebrew/sunshine first."
  exit 1
fi

if [[ ! -d "/Applications/VirtualHIDBroker.app" ]]; then
  echo "ERROR: libvirtualhid is not installed. Sunshine 2026 would ignore input."
  echo "Run: sudo setup-local-e2e.sh --install-virtualhid --dmg <libvirtualhid.dmg>"
  exit 1
fi

if ! pgrep -f "/Applications/VirtualHIDBroker.app/Contents/MacOS/VirtualHIDBroker" >/dev/null 2>&1; then
  echo "ERROR: Virtual HID Broker is installed but not running."
  echo "Run: sudo launchctl kickstart -k system/dev.lizardbyte.app.libvirtualhid"
  exit 1
fi

# A restarted Sunshine from an earlier failed run can hold the capture session
# and make every later run fail with a 503. Only test-owned paths are removed.
pkill -9 -f "${E2E_SUNSHINE_PATTERN}" 2>/dev/null || true
pkill -9 -f '/tmp/sunlight-e2e.*/e2e_target' 2>/dev/null || true
pkill -9 -f '/tmp/sunlight-e2e.*/vdisplay' 2>/dev/null || true
sleep 1

echo "==> Building Rust client and installer contracts"
bash tests/test_installer_logic.sh
cargo test
cargo build --release

echo "E2E work directory: ${WORK_DIR}"
echo "==> Starting the virtual display"
bash install-sunshine.sh --build-vdisplay-only "${WORK_DIR}/vdisplay"
VDISPLAY_ARGUMENTS=()
if [[ "${E2E_MAKE_MAIN:-1}" == "1" ]]; then
  VDISPLAY_ARGUMENTS+=(--make-main)
fi
"${WORK_DIR}/vdisplay" "${VDISPLAY_ARGUMENTS[@]}" > "${WORK_DIR}/vdisplay.out" 2> "${WORK_DIR}/vdisplay.err" &
VDISPLAY_PID=$!

DISPLAY_ID=""
for _ in $(seq 1 30); do
  if grep -q '^DISPLAY_ID=' "${WORK_DIR}/vdisplay.out"; then
    DISPLAY_ID="$(sed -n 's/^DISPLAY_ID=\([0-9][0-9]*\)$/\1/p' "${WORK_DIR}/vdisplay.out" | head -n1)"
    break
  fi
  sleep 0.2
done
if [[ -z "${DISPLAY_ID}" || "${DISPLAY_ID}" -le 0 ]]; then
  echo "FAIL: the virtual display did not report a positive DISPLAY_ID"
  cat "${WORK_DIR}/vdisplay.err" || true
  exit 1
fi
echo "Virtual display active: DISPLAY_ID=${DISPLAY_ID}"
if [[ "${E2E_MAKE_MAIN:-1}" == "1" ]]; then
  for _ in $(seq 1 50); do
    grep -q '^MAIN_DISPLAY=' "${WORK_DIR}/vdisplay.out" && break
    sleep 0.1
  done
  if grep -q '^MAIN_DISPLAY=' "${WORK_DIR}/vdisplay.out"; then
    echo "Virtual display is the main display"
    sleep "${E2E_MAIN_SETTLE:-2}"
  else
    echo "WARNING: virtual display could not be made main; mouse input may target another display"
  fi
fi

echo "==> Building and launching the E2E target"
/usr/bin/clang -fobjc-arc -framework Cocoa -framework CoreGraphics \
  tests/e2e_target.m -o "${WORK_DIR}/e2e_target"
/usr/bin/clang -fobjc-arc -framework Carbon \
  tests/input_source_probe.m -o "${WORK_DIR}/input_source_probe"
EVENTS_LOG="${WORK_DIR}/e2e-events.log"
"${WORK_DIR}/e2e_target" "${DISPLAY_ID}" "${EVENTS_LOG}" &
TARGET_PID=$!
for _ in $(seq 1 30); do
  grep -q '^READY ' "${EVENTS_LOG}" 2>/dev/null && break
  sleep 0.2
done
grep -q '^READY ' "${EVENTS_LOG}" || {
  echo "FAIL: e2e_target did not become ready"
  exit 1
}

echo "==> Starting Sunshine locked to the virtual display"
SUNSHINE_CONF_DIR="${WORK_DIR}/sunshine-conf"
mkdir -p "${SUNSHINE_CONF_DIR}"
cat > "${SUNSHINE_CONF_DIR}/sunshine.conf" <<EOF
sunshine_name = $(whoami)
origin_web_ui_allowed = lan
output_name = ${DISPLAY_ID}
file_state = ${SUNSHINE_CONF_DIR}/sunshine_state.json
credentials_file = ${SUNSHINE_CONF_DIR}/sunshine_state.json
pkey = ${SUNSHINE_CONF_DIR}/sunshine.key
cert = ${SUNSHINE_CONF_DIR}/sunshine.cert
EOF
"${SUNSHINE_BIN}" "${SUNSHINE_CONF_DIR}/sunshine.conf" --creds testuser testpass
"${SUNSHINE_BIN}" "${SUNSHINE_CONF_DIR}/sunshine.conf" > "${WORK_DIR}/sunshine.out" 2>&1 &
SUNSHINE_PID=$!
for _ in $(seq 1 40); do
  if curl -sS -m 10 -k "http://127.0.0.1:47989/serverinfo" | grep -q '<root status_code="200">'; then
    break
  fi
  sleep 0.25
done
curl -sS -m 10 -k "http://127.0.0.1:47989/serverinfo" | grep -q '<root status_code="200">' || {
  echo "FAIL: Sunshine did not start"
  cat "${WORK_DIR}/sunshine.out"
  exit 1
}

echo "==> Running the client E2E and proving same-controller restart"
# Start from alphanumeric so the genuine kana key sent by the client can only
# end on the Japanese source if Sunshine and the broker actually delivered it.
"${WORK_DIR}/input_source_probe" ABC
./target/release/sunlight \
  --e2e-verify 127.0.0.1 \
  --e2e-admin-user testuser \
  --e2e-admin-pass testpass \
  --e2e-events-log "${EVENTS_LOG}" \
  --e2e-restart-cmd "kill ${SUNSHINE_PID}; sleep 1; '${SUNSHINE_BIN}' '${SUNSHINE_CONF_DIR}/sunshine.conf' >> '${WORK_DIR}/sunshine2.out' 2>&1 & echo \$! > '${SUNSHINE_RESTART_PID_FILE}'" \
  --config-dir "${WORK_DIR}/client-cfg"

FINAL_INPUT_SOURCE="$("${WORK_DIR}/input_source_probe")"
echo "Host input source after the stream: ${FINAL_INPUT_SOURCE}"
if [[ "${FINAL_INPUT_SOURCE}" != *Kotoeri* ]]; then
  echo "FAIL: the kana key did not switch the host input source" >&2
  exit 1
fi

echo "============================================================"
echo "REAL E2E VERIFICATION SUITE PASSED"
echo "============================================================"
