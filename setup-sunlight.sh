#!/usr/bin/env bash
set -euo pipefail

# Client-only setup for the MacBook Pro. This script deliberately never installs
# Sunshine, never registers a launchd job, and never requests administrator
# privileges. Server setup belongs to the Mac Studio installer.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "${SCRIPT_DIR}"

MOONLIGHT_SUBMODULE="vendor/moonlight-common-c"
CLIENT_BINARY_NAME="sunlight"
DEFAULT_PREFIX="${HOME}/.local/bin"
CLIENT_CONFIG_DIR="${HOME}/Library/Application Support/sunlight-client"
BREW_PACKAGES=(cmake openssl@3 pkg-config)

PREFIX="${DEFAULT_PREFIX}"
CHECK_ONLY=0
RUN_QUALITY=1
RUN_TESTS=1
INSTALL_BINARY=1

log() {
  printf '==> %s\n' "$*"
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
Usage: ./setup-sunlight.sh [options]

Prepare a MacBook Pro as a Sunlight client without root privileges.

Options:
  --check          Verify prerequisites and exit; do not build or install.
  --skip-quality   Skip rustfmt and clippy checks.
  --skip-tests     Skip cargo tests.
  --no-install     Build and test, but do not install the client binary.
  --prefix <dir>   Install the client into <dir> (default: ~/.local/bin).
  -h, --help       Show this help.

This script never installs Sunshine and never creates launchd jobs.
EOF
}

parse_arguments() {
  while (($# > 0)); do
    case "$1" in
      --check)
        CHECK_ONLY=1
        ;;
      --skip-quality)
        RUN_QUALITY=0
        ;;
      --skip-tests)
        RUN_TESTS=0
        ;;
      --no-install)
        INSTALL_BINARY=0
        ;;
      --prefix)
        [[ $# -ge 2 ]] || fail "--prefix requires a directory"
        PREFIX="$2"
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

require_non_root_user() {
  if [[ "${EUID}" -eq 0 ]]; then
    fail "run this client setup as your normal user, not with sudo"
  fi
}

require_macos() {
  [[ "$(uname -s)" == "Darwin" ]] || fail "macOS is required"
}

require_apple_silicon() {
  if [[ "$(uname -m)" != "arm64" ]]; then
    warn "Apple Silicon is the supported client architecture; continuing on $(uname -m)"
  fi
}

require_xcode_tools() {
  if ! xcode-select -p >/dev/null 2>&1; then
    xcode-select --install >/dev/null 2>&1 || true
    fail "Xcode Command Line Tools are required; complete the installer and rerun"
  fi
  command -v clang >/dev/null 2>&1 || fail "clang was not found"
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

install_brew_packages() {
  local formula
  for formula in "${BREW_PACKAGES[@]}"; do
    if brew list --versions "${formula}" >/dev/null 2>&1; then
      continue
    fi
    log "Installing Homebrew package: ${formula}"
    brew install "${formula}"
  done
}

require_rust() {
  if command -v cargo >/dev/null 2>&1 && command -v rustc >/dev/null 2>&1; then
    return
  fi

  if ! command -v rustup-init >/dev/null 2>&1; then
    log "Installing the rustup toolchain manager"
    brew install rustup
  fi

  log "Installing a minimal stable Rust toolchain"
  rustup-init -y --profile minimal --default-toolchain stable
  # rustup writes this file during a user-local installation.
  # shellcheck disable=SC1091
  source "${HOME}/.cargo/env"
}

initialize_moonlight_submodule() {
  log "Initializing ${MOONLIGHT_SUBMODULE}"
  git submodule update --init --recursive "${MOONLIGHT_SUBMODULE}"
}

verify_moonlight_pin() {
  local recorded_commit
  local checked_out_commit
  recorded_commit="$(git ls-files --stage "${MOONLIGHT_SUBMODULE}" | awk 'NR == 1 {print $2}')"
  [[ -n "${recorded_commit}" ]] ||
    fail "${MOONLIGHT_SUBMODULE} is not recorded as a git submodule"
  checked_out_commit="$(git -C "${MOONLIGHT_SUBMODULE}" rev-parse HEAD)"
  if [[ "${recorded_commit}" != "${checked_out_commit}" ]]; then
    fail "moonlight-common-c pin mismatch: recorded ${recorded_commit}, checked out ${checked_out_commit}"
  fi
}

run_quality_checks() {
  log "Checking formatting"
  cargo fmt --all -- --check
  log "Running clippy with warnings denied"
  cargo clippy --all-targets --locked -- -D warnings
}

run_tests() {
  log "Running the Rust test suite"
  cargo test --all-targets --locked
  log "Running installer logic tests"
  bash tests/test_installer_logic.sh
}

build_release_binary() {
  log "Building the release client"
  cargo build --release --locked
}

install_client_binary() {
  log "Installing ${CLIENT_BINARY_NAME} into ${PREFIX}"
  mkdir -p "${PREFIX}"
  install -m 0755 "target/release/${CLIENT_BINARY_NAME}" "${PREFIX}/${CLIENT_BINARY_NAME}"
  rm -f "${PREFIX}/sunlight-client"
}

prepare_client_config_directory() {
  log "Preparing the client identity directory"
  mkdir -p "${CLIENT_CONFIG_DIR}"
  chmod 700 "${CLIENT_CONFIG_DIR}"
}

# The client forwards physical key positions only, so both input sources the
# doubled-kana flow needs must be enabled locally: Japanese (the kana key's
# first press) and ABC (the doubled press's Eisu fallback on the host). This
# step only enables sources; it never rewrites the user's input-source
# hotkeys and never changes the currently selected source.
ensure_client_input_sources() {
  log "Enabling Japanese and ABC input sources"
  if defaults read com.apple.HIToolbox AppleEnabledInputSources 2>/dev/null | grep -q 'Kotoeri'; then
    log "Japanese input source is already enabled."
  else
    defaults write com.apple.HIToolbox AppleEnabledInputSources -array-add \
      '{ "Bundle ID" = "com.apple.inputmethod.Kotoeri.RomajiTyping"; "Input Mode" = "com.apple.inputmethod.Japanese"; InputSourceKind = "Input Mode"; }'
    defaults write com.apple.HIToolbox AppleEnabledInputSources -array-add \
      '{ "Bundle ID" = "com.apple.inputmethod.Kotoeri.RomajiTyping"; InputSourceKind = "Keyboard Input Method"; }'
  fi
  if defaults read com.apple.HIToolbox AppleEnabledInputSources 2>/dev/null | grep -q 'com.apple.keylayout.ABC'; then
    log "ABC input source is already enabled."
  else
    defaults write com.apple.HIToolbox AppleEnabledInputSources -array-add \
      '{ "Bundle ID" = "com.apple.keylayout.ABC"; InputSourceKind = "Keyboard Layout"; }'
  fi
  # The per-user input source agent caches the enabled source list at login;
  # relaunching it makes a newly written source selectable without a logout.
  launchctl kickstart -k "gui/$(id -u)/com.apple.TextInputMenuAgent" 2>/dev/null || true
  sleep 1
}

print_path_hint() {
  case ":${PATH}:" in
    *":${PREFIX}:"*)
      ;;
    *)
      printf '\nAdd the client directory to PATH for future shells:\n'
      printf '  export PATH="%s:$PATH"\n\n' "${PREFIX}"
      ;;
  esac
}

verify_client_binary() {
  log "Verifying the installed client"
  "${PREFIX}/${CLIENT_BINARY_NAME}" --version
}

main() {
  parse_arguments "$@"
  require_non_root_user
  require_macos
  require_apple_silicon
  require_xcode_tools
  require_homebrew
  install_brew_packages
  require_rust
  initialize_moonlight_submodule
  verify_moonlight_pin

  if [[ "${CHECK_ONLY}" -eq 1 ]]; then
    log "Client prerequisites verified"
    exit 0
  fi

  if [[ "${RUN_QUALITY}" -eq 1 ]]; then
    run_quality_checks
  fi

  if [[ "${RUN_TESTS}" -eq 1 ]]; then
    run_tests
  fi

  build_release_binary

  if [[ "${INSTALL_BINARY}" -eq 1 ]]; then
    install_client_binary
    prepare_client_config_directory
    ensure_client_input_sources
    verify_client_binary
    print_path_hint
  fi

  log "Client setup complete"
}

main "$@"
