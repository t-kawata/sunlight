#!/usr/bin/env bash
set -euo pipefail

# Install and verify LizardByte's Virtual HID Broker from a pinned release.
# This script never installs or starts Sunshine. It is shared by the Mac Studio
# installer and the single-Mac E2E setup so both use one reproducible source.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "${SCRIPT_DIR}"

BROKER_LABEL="dev.lizardbyte.app.libvirtualhid"
BROKER_APP="/Applications/VirtualHIDBroker.app"
BROKER_PLIST="/Library/LaunchDaemons/${BROKER_LABEL}.plist"
LIBVIRTUALHID_VERSION="v2026.1209.17.19"
LIBVIRTUALHID_URL="https://github.com/LizardByte/libvirtualhid/releases/download/${LIBVIRTUALHID_VERSION}/libvirtualhid-macOS-universal.dmg"
LIBVIRTUALHID_SHA256="ca7c5afecdc3109756376db3d980408d5c6ea7426ed8fa7be15f9d94441fc16e"
CACHE_DIR="${HOME}/Library/Caches/sunlight"
CACHED_DMG="${CACHE_DIR}/libvirtualhid-${LIBVIRTUALHID_VERSION}.dmg"

MODE="ensure"
DMG=""
DMG_SHA256=""
VIRTUALHID_MOUNT=""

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
Usage: ./install-libvirtualhid.sh [options]

Install the pinned LizardByte Virtual HID Broker. The script never starts
Sunshine. Run it as a normal user; it requests sudo only for the broker.

Options:
  --ensure             Install if missing and ensure the broker is running.
  --check              Verify installation and running state; do not change it.
  --download-only      Download and verify the pinned image, then exit.
  --dmg <path>         Override the pinned disk image.
  --sha256 <digest>    Verify a --dmg override.
  -h, --help           Show this help.
EOF
}

parse_arguments() {
  while (($# > 0)); do
    case "$1" in
      --ensure)
        MODE="ensure"
        ;;
      --check)
        MODE="check"
        ;;
      --download-only)
        MODE="download-only"
        ;;
      --dmg)
        [[ $# -ge 2 ]] || fail "--dmg requires a path"
        DMG="$2"
        shift
        ;;
      --sha256)
        [[ $# -ge 2 ]] || fail "--sha256 requires a digest"
        DMG_SHA256="$2"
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

cleanup_mount() {
  if [[ -n "${VIRTUALHID_MOUNT}" ]]; then
    hdiutil detach "${VIRTUALHID_MOUNT}" >/dev/null 2>&1 || true
    rmdir "${VIRTUALHID_MOUNT}" >/dev/null 2>&1 || true
    VIRTUALHID_MOUNT=""
  fi
}
trap cleanup_mount EXIT

require_macos() {
  [[ "$(uname -s)" == "Darwin" ]] || fail "macOS is required"
}

sha256_file() {
  shasum -a 256 "$1" | awk '{print $1}'
}

verify_dmg_checksum() {
  local dmg="$1"
  local expected="$2"
  local actual
  actual="$(sha256_file "${dmg}")"
  if [[ "${actual}" != "${expected}" ]]; then
    fail "libvirtualhid checksum mismatch: expected ${expected}, got ${actual}"
  fi
}

download_pinned_dmg() {
  command -v curl >/dev/null 2>&1 || fail "curl is required to download libvirtualhid"

  if [[ -f "${CACHED_DMG}" ]]; then
    if [[ "$(sha256_file "${CACHED_DMG}")" == "${LIBVIRTUALHID_SHA256}" ]]; then
      printf '%s\n' "${CACHED_DMG}"
      return
    fi
    warn "cached libvirtualhid image failed verification; downloading a fresh copy"
    rm -f "${CACHED_DMG}"
  fi

  mkdir -p "${CACHE_DIR}"
  local temporary_dmg
  temporary_dmg="$(mktemp "${CACHE_DIR}/libvirtualhid.XXXXXX")"
  log "Downloading libvirtualhid ${LIBVIRTUALHID_VERSION}"
  log "${LIBVIRTUALHID_URL}"
  if ! curl --fail --location --silent --show-error --retry 3 \
    --connect-timeout 15 --output "${temporary_dmg}" "${LIBVIRTUALHID_URL}"; then
    rm -f "${temporary_dmg}"
    fail "failed to download libvirtualhid; check the network or pass --dmg with --sha256"
  fi
  verify_dmg_checksum "${temporary_dmg}" "${LIBVIRTUALHID_SHA256}"
  mv "${temporary_dmg}" "${CACHED_DMG}"
  printf '%s\n' "${CACHED_DMG}"
}

resolve_dmg() {
  if [[ -n "${DMG}" ]]; then
    [[ -f "${DMG}" ]] || fail "libvirtualhid disk image not found: ${DMG}"
    if [[ -n "${DMG_SHA256}" ]]; then
      verify_dmg_checksum "${DMG}" "${DMG_SHA256}"
    else
      warn "--dmg override is not checksum-verified; use --sha256 for reproducibility"
    fi
    printf '%s\n' "${DMG}"
    return
  fi
  download_pinned_dmg
}

virtualhid_installed() {
  [[ -d "${BROKER_APP}" && -f "${BROKER_PLIST}" ]]
}

virtualhid_running() {
  pgrep -x VirtualHIDBroker >/dev/null 2>&1
}

wait_for_virtualhid() {
  local attempt
  for attempt in $(seq 1 60); do
    if virtualhid_running; then
      return 0
    fi
    sleep 0.5
  done
  return 1
}

start_virtualhid() {
  if virtualhid_running; then
    return
  fi
  if [[ "${EUID}" -eq 0 ]]; then
    launchctl kickstart -k "system/${BROKER_LABEL}"
  elif sudo -n true 2>/dev/null; then
    sudo -n launchctl kickstart -k "system/${BROKER_LABEL}"
  elif [[ -t 0 ]]; then
    log "Administrator permission is required to start the input broker"
    sudo launchctl kickstart -k "system/${BROKER_LABEL}"
  else
    cat >&2 <<EOF
The input broker is installed but not running. Start it with:
  sudo launchctl kickstart -k system/${BROKER_LABEL}
EOF
    exit 3
  fi
  wait_for_virtualhid ||
    fail "the input broker did not start within 30 seconds"
}

install_from_image() {
  local dmg="$1"
  [[ "${EUID}" -eq 0 ]] || fail "install_from_image requires root"

  if [[ -f "/Volumes/libvirtualhid/Install libvirtualhid.command" ]]; then
    hdiutil detach "/Volumes/libvirtualhid" >/dev/null 2>&1 ||
      warn "could not detach the existing libvirtualhid volume"
  fi

  local mount_point
  mount_point="$(mktemp -d /tmp/libvirtualhid-mount.XXXXXX)"
  hdiutil attach -nobrowse -readonly -mountpoint "${mount_point}" "${dmg}" >/dev/null
  VIRTUALHID_MOUNT="${mount_point}"

  local installer="${mount_point}/Install libvirtualhid.command"
  [[ -f "${installer}" ]] || fail "libvirtualhid installer is missing from ${mount_point}"

  log "Installing libvirtualhid from the verified image"
  bash "${installer}"

  virtualhid_installed || fail "libvirtualhid finished but its broker files are missing"
  start_virtualhid
  log "libvirtualhid installation complete"
}

ensure_virtualhid() {
  if virtualhid_installed; then
    start_virtualhid
    log "libvirtualhid broker is ready"
    return
  fi

  local dmg
  dmg="$(resolve_dmg)"

  if [[ "${EUID}" -eq 0 ]]; then
    install_from_image "${dmg}"
    return
  fi

  if [[ -t 0 ]]; then
    log "Administrator permission is required to install the input broker"
    local checksum_arguments=()
    if [[ -n "${DMG_SHA256}" ]]; then
      checksum_arguments+=(--sha256 "${DMG_SHA256}")
    elif [[ -z "${DMG}" ]]; then
      checksum_arguments+=(--sha256 "${LIBVIRTUALHID_SHA256}")
    fi
    exec sudo -- "${BASH_SOURCE[0]}" --ensure --dmg "${dmg}" "${checksum_arguments[@]}"
  fi

  cat >&2 <<EOF
libvirtualhid is not installed. Install it with:
  sudo "${SCRIPT_DIR}/install-libvirtualhid.sh" --ensure
EOF
  exit 3
}

check_virtualhid() {
  local version="unknown"
  if virtualhid_installed; then
    version="$(plutil -extract CFBundleShortVersionString raw \
      "${BROKER_APP}/Contents/Info.plist" 2>/dev/null || echo unknown)"
  fi
  if virtualhid_installed && virtualhid_running; then
    log "libvirtualhid broker ${version} is installed and running"
    return 0
  fi
  if virtualhid_installed; then
    printf 'libvirtualhid broker %s is installed but not running\n' "${version}" >&2
    return 1
  fi
  printf 'libvirtualhid broker is not installed\n' >&2
  return 1
}

main() {
  parse_arguments "$@"
  require_macos

  case "${MODE}" in
    check)
      check_virtualhid
      ;;
    download-only)
      local downloaded_dmg
      downloaded_dmg="$(resolve_dmg)"
      log "Verified libvirtualhid image: ${downloaded_dmg}"
      ;;
    ensure)
      ensure_virtualhid
      ;;
    *)
      fail "unknown mode: ${MODE}"
      ;;
  esac
}

main "$@"
