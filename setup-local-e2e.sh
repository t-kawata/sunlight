#!/usr/bin/env bash
set -euo pipefail

# Test-only setup for the loopback E2E suite on a single Mac. Running this
# script without flags prepares every dependency, requests TCC consent, and
# executes the suite. It never registers Sunshine as a service.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "${SCRIPT_DIR}"

SUNSHINE_FORMULA="LizardByte/homebrew/sunshine"
QT_FORMULA="qtbase"
BROKER_INSTALLER="${SCRIPT_DIR}/install-libvirtualhid.sh"
CACHE_DIR="${HOME}/Library/Caches/sunlight"
TCC_PROBE_SOURCE="${SCRIPT_DIR}/tests/tcc_probe.m"
TCC_PROBE_BIN="${CACHE_DIR}/sunlight-tcc-probe"

CHECK_ONLY=0
REQUEST_TCC=0
OPEN_TCC=0
RUN_E2E=1
BROKER_ARGUMENTS=()

log() {
  printf '==> %s\n' "$*" >&2
}

warn() {
  printf 'WARNING: %s\n' "$*" >&2
}

fail() {
  printf 'ERROR: %s\n' "$*" >&2
  exit 1
}

usage() {
  cat <<'EOF'
Usage: ./setup-local-e2e.sh [options]

Prepare this Mac and run the single-machine Sunlight E2E suite. Running with no
options installs missing dependencies, asks for macOS permissions when needed,
and executes the suite. Sunshine is started only for the duration of the test.

Options:
  --check              Verify everything without changing anything.
  --no-run             Prepare dependencies but do not run the E2E suite.
  --request-tcc        Prompt for and wait on the required macOS permissions.
  --open-tcc           Open the macOS permission panes.
  --install-virtualhid Install or repair the input broker, then exit.
  --download-only      Download and verify the pinned broker image, then exit.
  --dmg <path>         Pass a specific broker disk image to the shared installer.
  --sha256 <digest>    Verify a --dmg override.
  -h, --help           Show this help.
EOF
}

parse_arguments() {
  while (($# > 0)); do
    case "$1" in
      --check)
        CHECK_ONLY=1
        ;;
      --no-run)
        RUN_E2E=0
        ;;
      --request-tcc)
        REQUEST_TCC=1
        ;;
      --open-tcc)
        OPEN_TCC=1
        ;;
      --install-virtualhid)
        BROKER_ARGUMENTS=(--ensure)
        ;;
      --download-only)
        BROKER_ARGUMENTS=(--download-only)
        ;;
      --dmg)
        [[ $# -ge 2 ]] || fail "--dmg requires a path"
        BROKER_ARGUMENTS+=(--dmg "$2")
        shift
        ;;
      --sha256)
        [[ $# -ge 2 ]] || fail "--sha256 requires a digest"
        BROKER_ARGUMENTS+=(--sha256 "$2")
        shift
        ;;
      -h|--help)
        usage
        exit 0
        ;;
      *)
        fail "unknown argument: $1"
        ;;
    esac
    shift
  done
}

require_macos() {
  [[ "$(uname -s)" == "Darwin" ]] || fail "macOS is required"
}

require_homebrew() {
  if ! command -v brew >/dev/null 2>&1; then
    local candidate
    for candidate in /opt/homebrew/bin/brew /usr/local/bin/brew; do
      if [[ -x "${candidate}" ]]; then
        eval "$("${candidate}" shellenv)"
        break
      fi
    done
  fi
  command -v brew >/dev/null 2>&1 ||
    fail "Homebrew is required; install it from https://brew.sh and rerun"
}

require_non_root() {
  if [[ "${EUID}" -eq 0 ]]; then
    fail "run this script as your normal user; it requests sudo only for the input broker"
  fi
}

assert_client_binary() {
  if [[ ! -x "${SCRIPT_DIR}/target/release/sunlight" ]]; then
    fail "client binary is missing; run ./setup-sunlight.sh first"
  fi
}

ensure_client_binary() {
  if [[ -x "${SCRIPT_DIR}/target/release/sunlight" ]]; then
    return
  fi
  log "Client binary is missing; running the client setup first"
  bash "${SCRIPT_DIR}/setup-sunlight.sh" --skip-tests
}

assert_sunshine_installed() {
  command -v sunshine >/dev/null 2>&1 ||
    fail "Sunshine is not installed; rerun without --check to install it"
}

assert_qtbase_installed() {
  local qt_prefix
  qt_prefix="$(brew --prefix "${QT_FORMULA}" 2>/dev/null || true)"
  if [[ -z "${qt_prefix}" || ! -d "${qt_prefix}/share/qt/plugins" ]]; then
    fail "qtbase is not installed; rerun without --check to install it"
  fi
}

ensure_sunshine() {
  if command -v sunshine >/dev/null 2>&1; then
    return
  fi
  log "Installing Sunshine; no service will be started"
  if ! brew tap | grep -qi 'lizardbyte/homebrew'; then
    brew tap LizardByte/homebrew
  fi
  HOMEBREW_NO_AUTO_UPDATE=1 brew install "${SUNSHINE_FORMULA}"
}

ensure_qtbase() {
  local qt_prefix
  qt_prefix="$(brew --prefix "${QT_FORMULA}" 2>/dev/null || true)"
  if [[ -n "${qt_prefix}" && -d "${qt_prefix}/share/qt/plugins" ]]; then
    return
  fi
  log "Installing qtbase for the Sunshine Qt platform plugin"
  brew install "${QT_FORMULA}"
}

ensure_broker() {
  log "Ensuring the libvirtualhid input broker"
  bash "${BROKER_INSTALLER}" --ensure
}

check_broker() {
  bash "${BROKER_INSTALLER}" --check ||
    fail "the libvirtualhid input broker is not ready"
}

install_broker_from_flags() {
  [[ ${#BROKER_ARGUMENTS[@]} -gt 0 ]] || fail "no broker action was requested"
  bash "${BROKER_INSTALLER}" "${BROKER_ARGUMENTS[@]}"
}

compile_tcc_probe() {
  mkdir -p "${CACHE_DIR}"
  if [[ ! -x "${TCC_PROBE_BIN}" || "${TCC_PROBE_SOURCE}" -nt "${TCC_PROBE_BIN}" ]]; then
    log "Building the TCC permission probe"
    /usr/bin/clang -fobjc-arc -framework Foundation -framework CoreGraphics \
      -framework ApplicationServices "${TCC_PROBE_SOURCE}" -o "${TCC_PROBE_BIN}"
  fi
}

tcc_probe() {
  "${TCC_PROBE_BIN}" "$@"
}

ensure_tcc_permissions() {
  compile_tcc_probe
  if tcc_probe --probe; then
    log "Screen Recording and Accessibility permissions are already granted"
    return
  fi

  log "macOS will now ask for Screen Recording and Accessibility permissions"
  tcc_probe --request >/dev/null 2>&1 || true

  local attempt output
  for attempt in $(seq 1 120); do
    if output="$(tcc_probe --probe)"; then
      log "${output}"
      return
    fi
    sleep 1
  done

  printf 'Current TCC state: %s\n' "${output:-unknown}" >&2
  cat >&2 <<'EOF'
macOS did not report both permissions as granted. This is an OS security
boundary: a script can request and detect TCC consent, but only the person at
the Mac can approve it. Approve the dialogs, then rerun:
  ./setup-local-e2e.sh --request-tcc
EOF
  exit 4
}

check_tcc_permissions() {
  compile_tcc_probe
  if ! tcc_probe --probe; then
    fail "TCC permissions are missing; run ./setup-local-e2e.sh --request-tcc"
  fi
}

open_tcc_panes() {
  open "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture" \
    >/dev/null 2>&1 || true
  open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility" \
    >/dev/null 2>&1 || true
}

run_local_e2e() {
  export QT_PLUGIN_PATH
  QT_PLUGIN_PATH="$(brew --prefix "${QT_FORMULA}")/share/qt/plugins"
  log "Running the loopback E2E suite"
  bash tests/run_e2e.sh
}

verify_prerequisites() {
  assert_client_binary
  assert_sunshine_installed
  assert_qtbase_installed
  check_broker
  check_tcc_permissions
}

main() {
  parse_arguments "$@"
  require_macos
  require_homebrew
  require_non_root

  if [[ "${CHECK_ONLY}" -eq 1 ]]; then
    verify_prerequisites
    log "Local E2E prerequisites verified"
    exit 0
  fi

  if [[ ${#BROKER_ARGUMENTS[@]} -gt 0 ]]; then
    install_broker_from_flags
    exit 0
  fi

  if [[ "${REQUEST_TCC}" -eq 1 ]]; then
    ensure_tcc_permissions
    exit 0
  fi

  ensure_client_binary
  ensure_sunshine
  ensure_qtbase
  ensure_broker
  ensure_tcc_permissions
  if [[ "${OPEN_TCC}" -eq 1 ]]; then
    open_tcc_panes
  fi

  if [[ "${RUN_E2E}" -eq 1 ]]; then
    run_local_e2e
  else
    log "Local E2E prerequisites are ready"
  fi
}

main "$@"
