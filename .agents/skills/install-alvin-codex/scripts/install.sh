#!/usr/bin/env bash
set -euo pipefail

readonly REPOSITORY_URL="https://github.com/alvinfu024-dotcom/codex.git"
readonly SOURCE_BRANCH="feat/native-status-dashboard-v147"
readonly INSTALL_DIR="${HOME}/.local/bin"
readonly INSTALL_PATH="${INSTALL_DIR}/codex"
readonly CONFIG_PATH="${CODEX_HOME:-${HOME}/.codex}/config.toml"
readonly SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"

BUILD_DIR=""
EXECUTABLE_BACKUP="none"
RESOLVED_COMMIT="unknown"

log() {
  printf '[install-alvin-codex] %s\n' "$*"
}

fail() {
  printf '[install-alvin-codex] error: %s\n' "$*" >&2
  exit 1
}

cleanup() {
  if [[ -n "${BUILD_DIR}" && -d "${BUILD_DIR}" ]]; then
    rm -rf -- "${BUILD_DIR}"
  fi
}

require_supported_platform() {
  case "$(uname -s)" in
    Darwin | Linux) ;;
    *) fail "only macOS and Linux are supported" ;;
  esac
}

require_commands() {
  local command_name
  for command_name in git cargo python3 install mktemp; do
    command -v "${command_name}" >/dev/null 2>&1 \
      || fail "missing required command: ${command_name}"
  done
}

next_backup_path() {
  local timestamp candidate suffix
  timestamp="$(date +%Y%m%d-%H%M%S)"
  candidate="${INSTALL_PATH}.backup-${timestamp}"
  suffix=1
  while [[ -e "${candidate}" || -L "${candidate}" ]]; do
    candidate="${INSTALL_PATH}.backup-${timestamp}.${suffix}"
    suffix=$((suffix + 1))
  done
  printf '%s' "${candidate}"
}

restore_executable() {
  local failed_path
  failed_path="${INSTALL_PATH}.failed-$(date +%Y%m%d-%H%M%S)"
  if [[ -e "${INSTALL_PATH}" || -L "${INSTALL_PATH}" ]]; then
    mv -- "${INSTALL_PATH}" "${failed_path}"
    log "moved failed installation to ${failed_path}"
  fi
  if [[ "${EXECUTABLE_BACKUP}" != "none" ]]; then
    mv -- "${EXECUTABLE_BACKUP}" "${INSTALL_PATH}"
    log "restored previous command to ${INSTALL_PATH}"
  fi
}

clone_latest() {
  local checkout_path remote_commit
  BUILD_DIR="$(mktemp -d "${TMPDIR:-/tmp}/alvin-codex-build.XXXXXX")"
  checkout_path="${BUILD_DIR}/codex"
  log "cloning ${REPOSITORY_URL} (${SOURCE_BRANCH})"
  git clone --branch "${SOURCE_BRANCH}" --single-branch \
    "${REPOSITORY_URL}" "${checkout_path}"
  RESOLVED_COMMIT="$(git -C "${checkout_path}" rev-parse HEAD)"
  remote_commit="$(git -C "${checkout_path}" rev-parse "origin/${SOURCE_BRANCH}")"
  [[ "${RESOLVED_COMMIT}" == "${remote_commit}" ]] \
    || fail "local HEAD does not match the cloned branch: ${RESOLVED_COMMIT}"
  log "resolved latest source commit: ${RESOLVED_COMMIT}"
}

build_release() {
  local checkout_path
  checkout_path="${BUILD_DIR}/codex"
  log "building latest branch release binary"
  cargo build --manifest-path "${checkout_path}/codex-rs/Cargo.toml" \
    --release --bin codex
  [[ -x "${checkout_path}/codex-rs/target/release/codex" ]] \
    || fail "release binary was not produced"
}

install_release() {
  local binary_path
  binary_path="${BUILD_DIR}/codex/codex-rs/target/release/codex"
  mkdir -p -- "${INSTALL_DIR}"
  if [[ -e "${INSTALL_PATH}" || -L "${INSTALL_PATH}" ]]; then
    EXECUTABLE_BACKUP="$(next_backup_path)"
    mv -- "${INSTALL_PATH}" "${EXECUTABLE_BACKUP}"
    log "backed up existing command to ${EXECUTABLE_BACKUP}"
  fi
  if ! install -m 755 "${binary_path}" "${INSTALL_PATH}"; then
    restore_executable
    fail "failed to install ${INSTALL_PATH}"
  fi
}

configure_dashboard() {
  local config_backup
  if ! config_backup="$(python3 "${SCRIPT_DIR}/configure_tui.py" "${CONFIG_PATH}")"; then
    restore_executable
    fail "failed to update ${CONFIG_PATH}"
  fi
  log "configuration backup: ${config_backup}"
}

dry_run() {
  require_supported_platform
  require_commands
  log "preflight passed"
  log "source: ${REPOSITORY_URL}#${SOURCE_BRANCH} (latest HEAD)"
  log "install target: ${INSTALL_PATH}"
  log "configuration target: ${CONFIG_PATH}"
}

main() {
  if [[ "${1:-}" == "--dry-run" ]]; then
    [[ "$#" -eq 1 ]] || fail "--dry-run does not accept extra arguments"
    dry_run
    return
  fi
  [[ "$#" -eq 0 ]] || fail "unsupported argument: ${1}"
  trap cleanup EXIT
  require_supported_platform
  require_commands
  clone_latest
  build_release
  install_release
  configure_dashboard
  log "installed version: $("${INSTALL_PATH}" --version)"
  log "source commit: ${RESOLVED_COMMIT}"
  log "command path: ${INSTALL_PATH}"
  log "executable backup: ${EXECUTABLE_BACKUP}"
  log "restart active Codex sessions to use the new binary"
}

main "$@"
