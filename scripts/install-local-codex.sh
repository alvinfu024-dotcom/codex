#!/usr/bin/env bash
set -euo pipefail

readonly SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
readonly REPO_ROOT="$(cd -- "${SCRIPT_DIR}/.." && pwd)"
readonly CODEX_RS_DIR="${REPO_ROOT}/codex-rs"
readonly INSTALL_DIR="${CODEX_INSTALL_DIR:-${HOME}/.local/bin}"
readonly INSTALL_PATH="${INSTALL_DIR}/codex"
readonly CUSTOM_PATH="${INSTALL_DIR}/codex-custom"
readonly ORIGINAL_PATH="${INSTALL_DIR}/codex-original"
readonly STATE_DIR="${CODEX_LOCAL_INSTALL_STATE_DIR:-${HOME}/.local/share/codex-custom/local-install}"
readonly BUILDS_DIR="${CODEX_LOCAL_INSTALL_BUILDS_DIR:-${STATE_DIR}/builds}"
readonly STATE_FILE="${STATE_DIR}/state.env"

BUILD_COMMIT="unknown"
BUILD_DIR=""
INSTALLED_BINARY=""
PREVIOUS_CODEX=""
PREVIOUS_CODEX_IS_LINK="0"
PREVIOUS_CODEX_TARGET=""
PREVIOUS_CODEX_LOCAL_BACKUP=""

log() {
  printf '[install-local-codex] %s\n' "$*"
}

fail() {
  printf '[install-local-codex] error: %s\n' "$*" >&2
  exit 1
}

usage() {
  cat <<'EOF'
Usage: scripts/install-local-codex.sh [--restore]

Builds codex-rs locally, installs it as ~/.local/bin/codex-custom, and points
~/.local/bin/codex at that build while preserving the previous command as
~/.local/bin/codex-original.

Environment:
  CODEX_INSTALL_DIR                  Directory for codex entrypoints.
  CODEX_LOCAL_INSTALL_STATE_DIR      Directory for installer state.
  CODEX_LOCAL_INSTALL_BUILDS_DIR     Directory for copied release binaries.
EOF
}

require_commands() {
  local command_name
  for command_name in cargo date install ln mkdir mv readlink rm uname; do
    command -v "${command_name}" >/dev/null 2>&1 ||
      fail "missing required command: ${command_name}"
  done
}

require_workspace() {
  [[ -f "${CODEX_RS_DIR}/Cargo.toml" ]] ||
    fail "could not find codex-rs workspace at ${CODEX_RS_DIR}"
}

resolve_existing_codex() {
  if [[ -e "${INSTALL_PATH}" || -L "${INSTALL_PATH}" ]]; then
    PREVIOUS_CODEX="${INSTALL_PATH}"
    return
  fi

  local resolved
  resolved="$(PATH="$(path_without_install_dir)" command -v codex || true)"
  if [[ -n "${resolved}" ]]; then
    PREVIOUS_CODEX="${resolved}"
  fi
}

path_without_install_dir() {
  local current_path part output
  current_path="${PATH:-}"
  output=""

  while [[ "${current_path}" == *:* ]]; do
    part="${current_path%%:*}"
    current_path="${current_path#*:}"
    append_path_part "${part}" output
  done
  append_path_part "${current_path}" output
  printf '%s' "${output}"
}

append_path_part() {
  local part="$1"
  [[ "${part}" != "${INSTALL_DIR}" ]] || return 0
  if [[ -z "${output}" ]]; then
    output="${part}"
  else
    output="${output}:${part}"
  fi
}

capture_previous_link_state() {
  if [[ -L "${INSTALL_PATH}" ]]; then
    PREVIOUS_CODEX_IS_LINK="1"
    PREVIOUS_CODEX_TARGET="$(readlink "${INSTALL_PATH}")"
  fi
  return 0
}

backup_local_file() {
  local backup_path
  [[ -e "${INSTALL_PATH}" && ! -L "${INSTALL_PATH}" ]] || return 0

  backup_path="${STATE_DIR}/backups/codex-$(date +%Y%m%d-%H%M%S)"
  mkdir -p -- "$(dirname -- "${backup_path}")"
  mv -- "${INSTALL_PATH}" "${backup_path}"
  PREVIOUS_CODEX="${backup_path}"
  PREVIOUS_CODEX_LOCAL_BACKUP="1"
  log "backed up existing ${INSTALL_PATH} to ${backup_path}"
  return 0
}

build_codex() {
  log "building local codex release"
  cargo build --manifest-path "${CODEX_RS_DIR}/Cargo.toml" --release --bin codex
  BUILD_DIR="${CODEX_RS_DIR}/target/release"
  [[ -x "${BUILD_DIR}/codex" ]] || fail "release binary was not produced"

  if command -v git >/dev/null 2>&1; then
    BUILD_COMMIT="$(git -C "${REPO_ROOT}" rev-parse --short=12 HEAD 2>/dev/null || printf unknown)"
  fi
}

copy_release_binary() {
  local build_id
  build_id="${BUILD_COMMIT}-$(date +%Y%m%d-%H%M%S)"
  INSTALLED_BINARY="${BUILDS_DIR}/${build_id}/codex"
  mkdir -p -- "$(dirname -- "${INSTALLED_BINARY}")"
  install -m 755 "${BUILD_DIR}/codex" "${INSTALLED_BINARY}"
}

write_state_file() {
  mkdir -p -- "${STATE_DIR}"
  {
    printf 'BUILD_COMMIT=%q\n' "${BUILD_COMMIT}"
    printf 'INSTALLED_BINARY=%q\n' "${INSTALLED_BINARY}"
    printf 'PREVIOUS_CODEX=%q\n' "${PREVIOUS_CODEX}"
    printf 'PREVIOUS_CODEX_IS_LINK=%q\n' "${PREVIOUS_CODEX_IS_LINK}"
    printf 'PREVIOUS_CODEX_TARGET=%q\n' "${PREVIOUS_CODEX_TARGET}"
    printf 'PREVIOUS_CODEX_LOCAL_BACKUP=%q\n' "${PREVIOUS_CODEX_LOCAL_BACKUP}"
    printf 'INSTALL_PATH=%q\n' "${INSTALL_PATH}"
    printf 'CUSTOM_PATH=%q\n' "${CUSTOM_PATH}"
    printf 'ORIGINAL_PATH=%q\n' "${ORIGINAL_PATH}"
  } >"${STATE_FILE}"
}

install_entrypoints() {
  local original_entrypoint_target
  mkdir -p -- "${INSTALL_DIR}"
  resolve_existing_codex
  capture_previous_link_state
  backup_local_file
  write_state_file

  ln -sfn -- "${INSTALLED_BINARY}" "${CUSTOM_PATH}"
  ln -sfn -- "${INSTALLED_BINARY}" "${INSTALL_PATH}"

  original_entrypoint_target="${PREVIOUS_CODEX}"
  if [[ "${PREVIOUS_CODEX_IS_LINK}" == "1" ]]; then
    original_entrypoint_target="${PREVIOUS_CODEX_TARGET}"
  fi

  if [[ -n "${original_entrypoint_target}" ]]; then
    ln -sfn -- "${original_entrypoint_target}" "${ORIGINAL_PATH}"
  elif [[ -e "${ORIGINAL_PATH}" || -L "${ORIGINAL_PATH}" ]]; then
    rm -f -- "${ORIGINAL_PATH}"
  fi
}

restore_install_path() {
  [[ -f "${STATE_FILE}" ]] || fail "no state file found at ${STATE_FILE}"
  # shellcheck disable=SC1090
  source "${STATE_FILE}"

  [[ "${INSTALL_PATH:-}" == "${INSTALL_DIR}/codex" ]] ||
    fail "state file target does not match current install directory"

  if [[ "${PREVIOUS_CODEX_IS_LINK:-0}" == "1" && -n "${PREVIOUS_CODEX_TARGET:-}" ]]; then
    ln -sfn -- "${PREVIOUS_CODEX_TARGET}" "${INSTALL_PATH}"
  elif [[ "${PREVIOUS_CODEX_LOCAL_BACKUP:-0}" == "1" && -n "${PREVIOUS_CODEX:-}" ]]; then
    mv -- "${PREVIOUS_CODEX}" "${INSTALL_PATH}"
  elif [[ -n "${PREVIOUS_CODEX:-}" ]]; then
    ln -sfn -- "${PREVIOUS_CODEX}" "${INSTALL_PATH}"
  else
    rm -f -- "${INSTALL_PATH}"
  fi

  rm -f -- "${CUSTOM_PATH}" "${ORIGINAL_PATH}"
  log "restored ${INSTALL_PATH}"
}

verify_install() {
  log "installed binary: ${INSTALLED_BINARY}"
  "${INSTALL_PATH}" --version
  log "codex entrypoint: ${INSTALL_PATH}"
  log "custom entrypoint: ${CUSTOM_PATH}"
  if [[ -n "${PREVIOUS_CODEX}" ]]; then
    log "original entrypoint: ${ORIGINAL_PATH} -> ${PREVIOUS_CODEX}"
  else
    log "original entrypoint: none found"
  fi
  log "state file: ${STATE_FILE}"
}

main() {
  case "${1:-}" in
    "")
      require_commands
      require_workspace
      build_codex
      copy_release_binary
      install_entrypoints
      verify_install
      ;;
    --restore)
      require_commands
      restore_install_path
      ;;
    --help | -h)
      usage
      ;;
    *)
      fail "unsupported argument: ${1}"
      ;;
  esac
}

main "$@"
