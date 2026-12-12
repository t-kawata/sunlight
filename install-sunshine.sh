#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
VDISPLAY_SOURCE="${SCRIPT_DIR}/installer/macstudio-vdisplay.m"
INPUT_SELECT_SOURCE="${SCRIPT_DIR}/installer/select-input-source.m"
INPUT_SELECT_BIN="/usr/local/bin/sunlight-select-input"
VDISPLAY_PLIST_SOURCE="${SCRIPT_DIR}/installer/com.macstudio.vdisplay.plist"
SUNSHINE_PLIST_SOURCE="${SCRIPT_DIR}/installer/com.lizardbyte.sunshine.plist"
KBDTYPE_SOURCE="${SCRIPT_DIR}/installer/sunlight-kbdtype.m"
KBDTYPE_DYLIB="/usr/local/lib/sunlight-kbdtype.dylib"
VDISPLAY_BIN="/usr/local/bin/macstudio-vdisplay"
SUNSHINE_BIN="/opt/homebrew/bin/sunshine"
INPUT_BROKER_APP="/Applications/VirtualHIDBroker.app"
INPUT_BROKER_PLIST="/Library/LaunchDaemons/dev.lizardbyte.app.libvirtualhid.plist"
SUNSHINE_LOG="/tmp/sunshine.out.log"
SUNSHINE_CAPTURE_CHECK_TIMEOUT_SECONDS=30
SUNSHINE_CAPTURE_CHECK_INTERVAL_SECONDS=1

check_input_broker() {
  [[ -d "${INPUT_BROKER_APP}" && -f "${INPUT_BROKER_PLIST}" ]] || return 1
  pgrep -x VirtualHIDBroker >/dev/null 2>&1
}

wait_for_input_broker() {
  local attempt
  for attempt in $(seq 1 60); do
    if check_input_broker; then
      return 0
    fi
    sleep 0.5
  done
  return 1
}

ensure_input_broker() {
  # The server installer is the single entry point on the Mac Studio. It must
  # repair a stopped broker itself instead of printing a follow-up command.
  if check_input_broker; then
    return 0
  fi
  echo "==> Repairing the libvirtualhid input broker"
  if [[ ! -d "${INPUT_BROKER_APP}" || ! -f "${INPUT_BROKER_PLIST}" ]]; then
    bash "${SCRIPT_DIR}/install-libvirtualhid.sh" --ensure
  else
    launchctl kickstart -k "system/dev.lizardbyte.app.libvirtualhid" || true
  fi
  wait_for_input_broker
}

find_homebrew() {
  local candidate
  for candidate in /opt/homebrew/bin/brew /usr/local/bin/brew; do
    if [[ -x "${candidate}" ]]; then
      printf '%s\n' "${candidate}"
      return 0
    fi
  done
  return 1
}

ensure_sunshine_installed() {
  if [[ -x "${SUNSHINE_BIN}" ]]; then
    return
  fi

  local brew_bin
  brew_bin="$(find_homebrew)" ||
    {
      echo "ERROR: Homebrew is not installed; install it before this script." >&2
      exit 1
    }

  echo "==> Installing Sunshine with Homebrew"
  sudo -u "${TARGET_USER}" "${brew_bin}" tap LizardByte/homebrew >/dev/null 2>&1 || true
  sudo -u "${TARGET_USER}" env HOMEBREW_NO_AUTO_UPDATE=1 \
    "${brew_bin}" install LizardByte/homebrew/sunshine
  if [[ ! -x "${SUNSHINE_BIN}" ]]; then
    echo "ERROR: Sunshine installation did not create ${SUNSHINE_BIN}." >&2
    exit 1
  fi
}

check_sunshine_paired() {
  local state_file="$1"
  [[ -f "${state_file}" ]] || return 1
  python3 - "${state_file}" <<'PY'
import json
import sys

try:
    with open(sys.argv[1], "r", encoding="utf-8") as handle:
        data = json.load(handle)
    devices = data.get("root", {}).get("named_devices", [])
    sys.exit(0 if isinstance(devices, list) and len(devices) >= 1 else 1)
except Exception:
    sys.exit(1)
PY
}

check_sunshine_log() {
  local log_file="$1"
  [[ -f "${log_file}" ]] || return 1
  ! grep -qE 'No screen capture permission|Platform failed to initialize|Unable to find display or encoder' "${log_file}"
}

# Sunlight input failures are keyboard/mouse only. Gamepad warnings
# ('gamepads.virtualhid-not-available', 'No gamepad input is available') are
# logged by every Sunshine boot when no virtual gamepad answers yet; Sunlight
# never uses gamepads, so they must never fail installation (2026-12-12 false
# failure on a healthy Mac Studio boot).
SUNSHINE_INPUT_FAILURE_PATTERN='accessibility permission.*(denied|not granted|failed)|failed to create.*accessibility|AXIsProcessTrusted.*(false|denied|not trusted)|Unable to create libvirtualhid runtime|create libvirtualhid (keyboard|mouse) failed'

check_sunshine_input_log() {
  # Input failures must be judged on the current boot window only. Scanning
  # the whole appended launchd log fails every later healthy restart because
  # an earlier boot's warnings remain in the file forever. The caller passes
  # the window extracted by wait_for_sunshine_capture_ready (or a test file).
  local log_file="$1"
  [[ -f "${log_file}" ]] || return 1
  ! grep -qiE "${SUNSHINE_INPUT_FAILURE_PATTERN}" "${log_file}"
}

# The keyboard-type dylib logs one ready line after it creates the session
# tap. The uid check rejects the LoginWindow Sunshine instance's line, which
# cannot carry the target user's Accessibility grant.
check_keyboard_type_log() {
  local log_file="$1"
  local target_uid="${2:-}"
  [[ -f "${log_file}" ]] || return 1
  if [[ -n "${target_uid}" ]]; then
    grep -qE "\[sunlight-kbdtype\] tap ready uid=${target_uid}( |$)" "${log_file}"
  else
    grep -q '\[sunlight-kbdtype\] tap ready ' "${log_file}"
  fi
}

# The dylib retries tap creation for up to 15 seconds while the user session
# settles. Sample the current boot window each second instead of checking once
# and misreporting a slow-but-successful tap as a failure.
wait_for_keyboard_type_tap() {
  local log_file="$1"
  local target_uid="$2"
  local offset="${SUNSHINE_BOOT_OFFSET:-0}"
  local attempt window_file
  window_file="$(mktemp)"
  for attempt in $(seq 1 "${SUNSHINE_CAPTURE_CHECK_TIMEOUT_SECONDS}"); do
    if [[ -f "${log_file}" ]]; then
      tail -c "+$((offset + 1))" "${log_file}" > "${window_file}" || true
      if check_keyboard_type_log "${window_file}" "${target_uid}"; then
        rm -f "${window_file}"
        return 0
      fi
    fi
    sleep 1
  done
  rm -f "${window_file}"
  return 1
}

# Judge one log window (the bytes after start_offset) from a single Sunshine
# boot. Capture failures are fatal before the main loop. Input-init failures
# are also fatal, but only when they belong to THIS boot window; older boots
# in the appended launchd log must never fail a healthy restart (the earlier
# offset bug), and encoder-probing noise such as a failed AV1 trial that
# Sunshine itself ignores must never fail a boot that reached a working
# encoder. Returns 0 only when the window contains 'Starting main loop' and
# neither failure class. Deterministic and unit-testable without launchd.
judge_sunshine_boot_window() {
  local window_log="$1"
  if grep -qE 'No screen capture permission|Platform failed to initialize|Unable to find display or encoder' "${window_log}"; then
    return 1
  fi
  if grep -qiE "${SUNSHINE_INPUT_FAILURE_PATTERN}" "${window_log}"; then
    return 1
  fi
  grep -q 'Starting main loop' "${window_log}"
}

wait_for_sunshine_capture_ready() {
  # launchd appends to the Sunshine log, so judge only output produced after
  # this restart; earlier attempts can contain permanent failure lines.
  local log_file="${1:-${SUNSHINE_LOG}}"
  local start_offset="${2:-}"
  if [[ -z "${start_offset}" ]]; then
    start_offset=0
    if [[ -f "${log_file}" ]]; then
      start_offset="$(wc -c < "${log_file}" | tr -d ' ')"
    fi
  fi
  # Publish the judged window so later input checks reuse the same offset
  # instead of rescanning the whole appended log.
  SUNSHINE_BOOT_OFFSET="${start_offset}"

  local attempt window_file
  window_file="$(mktemp)"
  trap 'rm -f "${window_file}"' RETURN
  for attempt in $(seq 1 "${SUNSHINE_CAPTURE_CHECK_TIMEOUT_SECONDS}"); do
    if [[ -f "${log_file}" ]]; then
      local current_size
      current_size="$(wc -c < "${log_file}" | tr -d ' ')"
      # A rotated/truncated log shrinks below the offset; judge from the
      # start of the new file instead of waiting forever on an empty tail.
      if [[ "${current_size}" -lt "${start_offset}" ]]; then
        start_offset=0
        SUNSHINE_BOOT_OFFSET=0
      fi
      if [[ "${current_size}" -gt "${start_offset}" ]]; then
        tail -c "+$((start_offset + 1))" "${log_file}" > "${window_file}"
        if judge_sunshine_boot_window "${window_file}"; then
          return 0
        fi
        if grep -qE 'No screen capture permission|Platform failed to initialize|Unable to find display or encoder' "${window_file}"; then
          return 1
        fi
        if grep -q 'Starting main loop' "${window_file}" && \
           grep -qiE "${SUNSHINE_INPUT_FAILURE_PATTERN}" "${window_file}"; then
          return 1
        fi
      fi
    fi
    sleep "${SUNSHINE_CAPTURE_CHECK_INTERVAL_SECONDS}"
  done
  return 1
}

build_vdisplay_binary() {
  local output_binary="$1"
  /usr/bin/clang -fobjc-arc -framework Foundation -framework CoreGraphics \
    "${VDISPLAY_SOURCE}" -o "${output_binary}"
}

# The host types with its own input source, so a Japanese source must be
# enabled for the JIS keys and romaji input to work. Sunlight forwards the
# kana key as the host's own kana key, so the installer only enables the
# source; it must not rewrite the user's input-source hotkeys.
# The Mac Studio setup stays single-entry-point, so this installer enables
# the source itself instead of asking for a follow-up command.
ensure_japanese_input() {
  local target_user="$1"
  if sudo -u "${target_user}" defaults read com.apple.HIToolbox AppleEnabledInputSources 2>/dev/null | grep -q 'Kotoeri'; then
    echo "Japanese input source is already enabled."
  else
    echo "==> Enabling the Japanese input source"
    sudo -u "${target_user}" defaults write com.apple.HIToolbox AppleEnabledInputSources -array-add \
      '{ "Bundle ID" = "com.apple.inputmethod.Kotoeri.RomajiTyping"; "Input Mode" = "com.apple.inputmethod.Japanese"; InputSourceKind = "Input Mode"; }'
    sudo -u "${target_user}" defaults write com.apple.HIToolbox AppleEnabledInputSources -array-add \
      '{ "Bundle ID" = "com.apple.inputmethod.Kotoeri.RomajiTyping"; InputSourceKind = "Keyboard Input Method"; }'
  fi
  # The per-user input source agent caches the enabled source list at login;
  # relaunching it makes a newly written source selectable without a logout.
  # `killall` leaves this agent stopped (verified on this Mac: it does not
  # respawn), so use launchd kickstart instead, which restarts it in place.
  sudo -u "${target_user}" launchctl kickstart -k \
    "gui/$(sudo -u "${target_user}" id -u)/com.apple.TextInputMenuAgent" 2>/dev/null || true
  sleep 1
}

# The doubled-kana Eisu fallback selects ABC at runtime, so ABC must be an
# enabled source on the host. Without it the helper's TISSelectInputSource
# call has nothing selectable and the doubled press does nothing. Enabling
# ABC here must not change the host's selected source: select_jis_input
# still puts the host on Japanese at the end of installation.
ensure_abc_input() {
  local target_user="$1"
  if sudo -u "${target_user}" defaults read com.apple.HIToolbox AppleEnabledInputSources 2>/dev/null | grep -q 'com.apple.keylayout.ABC'; then
    echo "ABC input source is already enabled."
  else
    echo "==> Enabling the ABC input source (doubled-kana Eisu fallback)"
    sudo -u "${target_user}" defaults write com.apple.HIToolbox AppleEnabledInputSources -array-add \
      '{ "Bundle ID" = "com.apple.keylayout.ABC"; InputSourceKind = "Keyboard Layout"; }'
  fi
  sudo -u "${target_user}" launchctl kickstart -k \
    "gui/$(sudo -u "${target_user}" id -u)/com.apple.TextInputMenuAgent" 2>/dev/null || true
  sleep 1
}

build_input_select() {
  local output_binary="$1"
  /usr/bin/clang -fobjc-arc -framework Carbon \
    "${INPUT_SELECT_SOURCE}" -o "${output_binary}"
}

# Force the host keyboard type to JIS without a physical keyboard. The Mac
# Studio can run headless, and com.apple.keyboardtype is keyed by a connected
# keyboard device, so no defaults entry can apply. Sunshine loads this dylib
# and tags its synthesized key events with the JIS layout table instead.
build_kbdtype_dylib() {
  local output_dylib="$1"
  mkdir -p "$(dirname "${output_dylib}")"
  # Carbon provides the Text Input Source APIs the doubled-kana Eisu fallback
  # uses to select ABC; without it this build fails to link.
  /usr/bin/clang -dynamiclib -O2 -framework ApplicationServices -framework Carbon \
    "${KBDTYPE_SOURCE}" -o "${output_dylib}"
}

# Puts the host on the Japanese input source, matching the dedicated JIS
# keyboard this client is used with. Moonlight streams key positions, so the
# host layout must match the client keyboard: an ABC (US) layout turns
# Shift+BracketLeft into "{" instead of the JIS "、" and Alt+Backslash into a
# different glyph. The kana key then reaches the host as itself.
select_jis_input() {
  local target_user="$1"
  if [[ ! -x "${INPUT_SELECT_BIN}" ]]; then
    return 0
  fi
  if sudo -u "${target_user}" "${INPUT_SELECT_BIN}" "Kotoeri.RomajiTyping.Japanese"; then
    echo "Host input source set to Japanese (JIS)."
  else
    echo "WARNING: could not select the Japanese input source; punctuation keys may differ." >&2
  fi
}

write_sunshine_conf() {
  local conf_dir="$1"
  local target_name="$2"
  local owner="${3:-}"
  local conf_file="${conf_dir}/sunshine.conf"
  local temporary_file

  mkdir -p "${conf_dir}"
  touch "${conf_file}"
  temporary_file="$(mktemp)"
  grep -vE '^(sunshine_name|origin_web_ui_allowed|keyboard|mouse|controller)[[:space:]]*=' "${conf_file}" > "${temporary_file}" || true
  {
    printf 'sunshine_name = %s\n' "${target_name}"
    printf 'origin_web_ui_allowed = lan\n'
    printf 'keyboard = enabled\n'
    printf 'mouse = enabled\n'
    printf 'controller = enabled\n'
  } >> "${temporary_file}"
  mv "${temporary_file}" "${conf_file}"
  if [[ -n "${owner}" ]]; then
    chown -R "${owner}" "${conf_dir}"
  fi
  chmod 700 "${conf_dir}"
  chmod 600 "${conf_file}"
}

write_plists() {
  local output_dir="$1"
  mkdir -p "${output_dir}"
  sed "s#/opt/homebrew/bin/sunshine#${SUNSHINE_BIN}#g" \
    "${VDISPLAY_PLIST_SOURCE}" > "${output_dir}/com.macstudio.vdisplay.plist"
  sed "s#/opt/homebrew/bin/sunshine#${SUNSHINE_BIN}#g" \
    "${SUNSHINE_PLIST_SOURCE}" > "${output_dir}/com.lizardbyte.sunshine.plist"
}

lint_plists() {
  local plist_dir="$1"
  plutil -lint "${plist_dir}/com.macstudio.vdisplay.plist"
  plutil -lint "${plist_dir}/com.lizardbyte.sunshine.plist"
}

case "${1:-}" in
  --build-vdisplay-only)
    build_vdisplay_binary "${2:?missing output path}"
    exit 0
    ;;
  --build-input-select-only)
    build_input_select "${2:?missing output path}"
    exit 0
    ;;
  --build-kbdtype-only)
    build_kbdtype_dylib "${2:?missing output path}"
    exit 0
    ;;
  --write-conf-only)
    write_sunshine_conf "${2:?missing conf directory}" "${3:?missing name}" ""
    exit 0
    ;;
  --write-plists-only)
    write_plists "${2:?missing output directory}"
    exit 0
    ;;
  --lint-plists)
    lint_plists "${2:?missing plist directory}"
    exit 0
    ;;
  --check-paired-json)
    check_sunshine_paired "${2:?missing state json path}"
    exit $?
    ;;
  --check-input-broker)
    check_input_broker
    exit $?
    ;;
  --check-sunshine-log)
    check_sunshine_log "${2:?missing Sunshine log path}"
    exit $?
    ;;
  --check-sunshine-input-log)
    check_sunshine_input_log "${2:?missing Sunshine log path}"
    exit $?
    ;;
  --check-kbdtype-log)
    check_keyboard_type_log "${2:?missing Sunshine log path}" "${3:-}"
    exit $?
    ;;
  --wait-kbdtype-only)
    # Test hook: judge the same wait loop without launchd or sudo.
    SUNSHINE_CAPTURE_CHECK_TIMEOUT_SECONDS="${SUNLIGHT_TEST_CAPTURE_TIMEOUT:-1}"
    wait_for_keyboard_type_tap "${2:?missing Sunshine log path}" "${3:?missing target uid}"
    exit $?
    ;;
  --wait-capture-ready-only)
    # Test hook: judge a fixed log window without launchd or sudo.
    # Args: <log-file> <start-offset-bytes>
    SUNSHINE_CAPTURE_CHECK_TIMEOUT_SECONDS="${SUNLIGHT_TEST_CAPTURE_TIMEOUT:-1}"
    wait_for_sunshine_capture_ready "${2:?missing Sunshine log path}" "${3:-0}"
    exit $?
    ;;
  --ensure-japanese-input-only)
    # Test hook: run the same enablement the installer performs, and record
    # whether the Japanese source ends up enabled for the calling user.
    ensure_japanese_input "$(whoami)"
    if defaults read com.apple.HIToolbox AppleEnabledInputSources 2>/dev/null | grep -q 'Kotoeri'; then
      echo "SunshineJapaneseInputReady OK" > "${2:?missing output path}"
    else
      echo "SunshineJapaneseInputReady MISSING" > "${2:?missing output path}"
    fi
    exit 0
    ;;
  --ensure-abc-input-only)
    # Test hook: run the ABC enablement the installer performs, and record
    # whether the ABC source ends up enabled for the calling user.
    ensure_abc_input "$(whoami)"
    if defaults read com.apple.HIToolbox AppleEnabledInputSources 2>/dev/null | grep -q 'com.apple.keylayout.ABC'; then
      echo "SunshineAbcInputReady OK" > "${2:?missing output path}"
    else
      echo "SunshineAbcInputReady MISSING" > "${2:?missing output path}"
    fi
    exit 0
    ;;
esac

if [[ "${EUID}" -ne 0 ]]; then
  echo "ERROR: Run with sudo: sudo ./install-sunshine.sh" >&2
  exit 1
fi

TARGET_USER="${SUDO_USER:-}"
if [[ -z "${TARGET_USER}" || "${TARGET_USER}" == "root" ]]; then
  TARGET_USER="$(stat -f '%Su' /dev/console)"
fi
if [[ -z "${TARGET_USER}" || "${TARGET_USER}" == "root" || "${TARGET_USER}" == "loginwindow" ]]; then
  echo "ERROR: could not resolve a non-root macOS user" >&2
  exit 1
fi
TARGET_HOME="$(dscl . -read "/Users/${TARGET_USER}" NFSHomeDirectory | awk '{print $2}')"
TARGET_UID="$(id -u "${TARGET_USER}")"
USER_CONF_DIR="${TARGET_HOME}/.config/sunshine"
ROOT_CONF_DIR="/var/root/.config/sunshine"

echo "==> [1/6] Target identity: ${TARGET_USER} (UID: ${TARGET_UID})"
if fdesetup status | grep -q "FileVault is On"; then
  echo "WARNING: FileVault is on; cold-boot remote access requires it to be off." >&2
fi
ensure_sunshine_installed
ensure_input_broker

echo "==> [2/6] Building virtual display helper"
if ! xcode-select -p >/dev/null 2>&1; then
  xcode-select --install >/dev/null 2>&1 || true
  echo "ERROR: Xcode Command Line Tools are required; complete the installer and rerun." >&2
  exit 1
fi
mkdir -p /usr/local/bin /usr/local/lib
build_vdisplay_binary "${VDISPLAY_BIN}"
chown root:wheel "${VDISPLAY_BIN}"
chmod 755 "${VDISPLAY_BIN}"
build_input_select "${INPUT_SELECT_BIN}"
chown root:wheel "${INPUT_SELECT_BIN}"
chmod 755 "${INPUT_SELECT_BIN}"
build_kbdtype_dylib "${KBDTYPE_DYLIB}"
chown root:wheel "${KBDTYPE_DYLIB}"
chmod 644 "${KBDTYPE_DYLIB}"

echo "==> [3/6] Writing Sunshine configuration"
write_sunshine_conf "${USER_CONF_DIR}" "${TARGET_USER}" "${TARGET_USER}:staff"
write_sunshine_conf "${ROOT_CONF_DIR}" "${TARGET_USER}" "root:wheel"
ensure_japanese_input "${TARGET_USER}"
ensure_abc_input "${TARGET_USER}"
select_jis_input "${TARGET_USER}"

echo "==> [4/6] Installing LaunchAgents"
write_plists "/Library/LaunchAgents"
chown root:wheel /Library/LaunchAgents/com.macstudio.vdisplay.plist /Library/LaunchAgents/com.lizardbyte.sunshine.plist
chmod 644 /Library/LaunchAgents/com.macstudio.vdisplay.plist /Library/LaunchAgents/com.lizardbyte.sunshine.plist
lint_plists "/Library/LaunchAgents"

launchctl bootout "gui/${TARGET_UID}/com.macstudio.vdisplay" 2>/dev/null || true
launchctl bootout "gui/${TARGET_UID}/com.lizardbyte.sunshine" 2>/dev/null || true
launchctl bootstrap "gui/${TARGET_UID}" /Library/LaunchAgents/com.macstudio.vdisplay.plist
sleep 1
launchctl bootstrap "gui/${TARGET_UID}" /Library/LaunchAgents/com.lizardbyte.sunshine.plist

echo "==> [5/6] Grant Screen Recording and Accessibility to sunshine in System Settings."
echo "    Sunshine records the responsible process from its first launch, so"
echo "    permissions granted now only take effect after Sunshine restarts."
echo "    Add sunshine under BOTH Screen Recording and Accessibility, then"
echo "    press Enter here; this installer restarts Sunshine and the input"
echo "    broker, then verifies capture and input itself."
sudo -u "${TARGET_USER}" open "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture" || true
sudo -u "${TARGET_USER}" open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility" || true
read -r -p "Press Enter after granting both permissions > "
ensure_input_broker || {
  echo "ERROR: The libvirtualhid input broker could not be started." >&2
  echo "Installation is incomplete; rerun sudo bash install-sunshine.sh." >&2
  exit 1
}
# Capture the byte offset before the restart: the keyboard-type dylib logs
# its ready line as soon as Sunshine loads, which can be before the capture
# wait computes its own offset. Judging from the pre-restart offset keeps
# that line inside the boot window.
if [[ -f "${SUNSHINE_LOG}" ]]; then
  SUNSHINE_BOOT_OFFSET="$(wc -c < "${SUNSHINE_LOG}" | tr -d ' ')"
else
  SUNSHINE_BOOT_OFFSET=0
fi
launchctl kickstart -k "gui/${TARGET_UID}/com.lizardbyte.sunshine"
if ! wait_for_sunshine_capture_ready "${SUNSHINE_LOG}" "${SUNSHINE_BOOT_OFFSET}"; then
  echo "ERROR: Sunshine still cannot capture the virtual display after the TCC restart." >&2
  echo "       Recent Sunshine log:" >&2
  tail -n 30 "${SUNSHINE_LOG}" >&2 || true
  echo "1. Open System Settings > Privacy & Security > Screen Recording AND Accessibility." >&2
  echo "2. Confirm /opt/homebrew/bin/sunshine is enabled in BOTH lists." >&2
  echo "3. If it is missing from a list, add it with the + button; if it is present" >&2
  echo "   but still failing, toggle it off, on, then press Enter in this terminal." >&2
  echo "4. If macOS asks for a restart, restart this terminal and rerun:" >&2
  echo "     sudo bash install-sunshine.sh" >&2
  echo "   The final pairing sync is skipped until capture works." >&2
  exit 1
fi
echo "Sunshine capture is ready."
ensure_input_broker || {
  echo "ERROR: The libvirtualhid input broker is not running." >&2
  echo "Video can stream while mouse and keyboard are ignored. Installation is" >&2
  echo "incomplete; rerun sudo bash install-sunshine.sh." >&2
  exit 1
}
# Judge only the current boot window (bytes since the last restart), never
# the whole appended log: earlier boots' warnings are permanent in that file
# and would fail every healthy restart.
CURRENT_BOOT_WINDOW="$(mktemp)"
trap 'rm -f "${CURRENT_BOOT_WINDOW}"' EXIT
if [[ -f "${SUNSHINE_LOG}" && -n "${SUNSHINE_BOOT_OFFSET:-}" ]]; then
  tail -c "+$((SUNSHINE_BOOT_OFFSET + 1))" "${SUNSHINE_LOG}" > "${CURRENT_BOOT_WINDOW}" || true
fi
if ! check_sunshine_input_log "${CURRENT_BOOT_WINDOW}"; then
  echo "ERROR: Sunshine reported an input initialization failure after restart." >&2
  echo "Confirm /opt/homebrew/bin/sunshine is enabled under BOTH Screen Recording" >&2
  echo "and Accessibility in System Settings, then rerun this installer." >&2
  exit 1
fi
echo "Sunshine input is ready."
if ! wait_for_keyboard_type_tap "${SUNSHINE_LOG}" "${TARGET_UID}"; then
  echo "ERROR: the JIS keyboard-type tap did not start for ${TARGET_USER}." >&2
  echo "       Add /opt/homebrew/bin/sunshine to Privacy & Security > Accessibility," >&2
  echo "       then rerun sudo bash install-sunshine.sh." >&2
  exit 1
fi
echo "JIS keyboard type is enforced for streamed input."

echo "==> [6/6] Complete the Sunshine Web UI setup and PIN pairing."
sudo -u "${TARGET_USER}" open "https://localhost:47990" || true
while true; do
  read -r -p "Press Enter after pairing completes > "
  if check_sunshine_paired "${USER_CONF_DIR}/sunshine_state.json"; then
    break
  fi
  echo "The state file has no named_devices entry yet; complete PIN pairing first."
done

# The Web UI writes the user config, but Sunshine creates virtual keyboard and
# mouse devices through the broker at stream startup. Repair and re-verify the
# broker before declaring installation complete.
ensure_input_broker || {
  echo "ERROR: The libvirtualhid input broker stopped before installation completed." >&2
  echo "Installation is incomplete; rerun sudo bash install-sunshine.sh." >&2
  exit 1
}
# The broker may have been repaired after pairing-state sync; restart Sunshine
# once more only through the kickstart below so it binds the live broker.

cp -R "${USER_CONF_DIR}/"* "${ROOT_CONF_DIR}/"
chown -R root:wheel "${ROOT_CONF_DIR}"
chmod 700 "${ROOT_CONF_DIR}"
find "${ROOT_CONF_DIR}" -type f -exec chmod 600 {} \;
launchctl kickstart -k "gui/${TARGET_UID}/com.lizardbyte.sunshine"
echo "Installation complete. Run the C-03b cold-boot checklist before relying on LoginWindow capture."
