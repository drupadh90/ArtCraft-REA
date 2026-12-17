#!/usr/bin/env bash
set -euo pipefail

REPO_URL="${ARTCRAFT_REPO_URL:-https://github.com/drupadh90/ArtCraft-REA.git}"
ZIP_URL="${ARTCRAFT_ARCHIVE_URL:-https://github.com/drupadh90/ArtCraft-REA/archive/refs/heads/main.tar.gz}"
AGENT="${ARTCRAFT_AGENT:-generic}"
TARGET_DIR="${ARTCRAFT_SKILL_DIR:-}"
WITH_AGENTS_MD="${ARTCRAFT_INSTALL_AGENTS_MD:-0}"
LOCAL_REPO="${ARTCRAFT_LOCAL_REPO:-}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --agent)
      AGENT="${2:-generic}"
      shift 2
      ;;
    --dir)
      TARGET_DIR="${2:-}"
      shift 2
      ;;
    --local-repo)
      LOCAL_REPO="${2:-}"
      shift 2
      ;;
    --with-agents-md)
      WITH_AGENTS_MD="1"
      shift
      ;;
    --help|-h)
      cat <<'EOF'
Usage: install.sh [--agent generic|codex|antigravity|claude-code|cursor] [--dir <path>] [--local-repo <path>] [--with-agents-md]
Environment overrides:
  ARTCRAFT_SKILL_DIR           Explicit install path (default: .agents/skills/artcraft-rea, or .claude/skills/artcraft-rea for claude-code)
  ARTCRAFT_AGENT               Agent host preset (generic|codex|antigravity|claude-code|cursor)
  ARTCRAFT_LOCAL_REPO          Offline/local ArtCraft-REA directory fallback
  ARTCRAFT_INSTALL_AGENTS_MD   Set to 1 to copy templates/AGENTS.md into ./AGENTS.md if missing
EOF
      exit 0
      ;;
    -*)
      echo "error: unknown flag '$1' (run with --help)" >&2
      exit 1
      ;;
    *)
      if [[ -z "$TARGET_DIR" ]]; then
        TARGET_DIR="$1"
      fi
      shift
      ;;
  esac
done

if [[ -z "$TARGET_DIR" ]]; then
  case "$AGENT" in
    claude-code|claude)
      TARGET_DIR=".claude/skills/artcraft-rea"
      ;;
    *)
      TARGET_DIR=".agents/skills/artcraft-rea"
      ;;
  esac
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" 2>/dev/null && pwd || pwd)"

copy_local_repo() {
  local src="$1"
  local dst="$2"
  local tmp_abs_src tmp_abs_dst
  tmp_abs_src="$(cd "$src" && pwd)"
  mkdir -p "$dst"
  tmp_abs_dst="$(cd "$dst" && pwd)"
  if [[ "$tmp_abs_src" == "$tmp_abs_dst" ]]; then
    return 0
  fi
  if command -v git >/dev/null 2>&1 && [[ -d "$tmp_abs_src/.git" ]]; then
    if [[ -d "$dst/.git" ]]; then
      git -C "$dst" pull --ff-only "$tmp_abs_src" || true
    else
      rm -rf "$dst"
      git clone --depth 1 "$tmp_abs_src" "$dst"
    fi
  else
    mkdir -p "$dst"
    (cd "$tmp_abs_src" && tar --exclude='.git' --exclude='rust-core/target' --exclude='examples/*/target' -cf - .) | (cd "$dst" && tar -xf -)
  fi
}

retry_cmd() {
  local max_attempts=3
  local delay=2
  local attempt=1
  while [[ $attempt -le $max_attempts ]]; do
    if "$@"; then
      return 0
    fi
    if [[ $attempt -lt $max_attempts ]]; then
      echo "Attempt $attempt/$max_attempts failed; retrying in ${delay}s..." >&2
      sleep "$delay"
      delay=$((delay * 2))
    fi
    attempt=$((attempt + 1))
  done
  return 1
}

download_and_extract_tar() {
  local dst="$1"
  local tmp_tar
  tmp_tar="$(mktemp)"
  trap 'rm -f "$tmp_tar"' RETURN
  curl -fsSL --retry 3 --retry-delay 2 "$ZIP_URL" -o "$tmp_tar"
  mkdir -p "$dst"
  tar -xzf "$tmp_tar" --strip-components=1 -C "$dst"
}

if [[ -n "$LOCAL_REPO" ]]; then
  echo "Installing ArtCraft-REA from local repository '$LOCAL_REPO' -> '$TARGET_DIR'..."
  copy_local_repo "$LOCAL_REPO" "$TARGET_DIR"
elif [[ -f "$SCRIPT_DIR/SKILL.md" && -f "$SCRIPT_DIR/rust-core/Cargo.toml" && "${ARTCRAFT_FORCE_REMOTE:-0}" != "1" ]]; then
  echo "Installing ArtCraft-REA from local checkout '$SCRIPT_DIR' -> '$TARGET_DIR'..."
  copy_local_repo "$SCRIPT_DIR" "$TARGET_DIR"
else
  mkdir -p "$(dirname "$TARGET_DIR")"
  if [[ -d "$TARGET_DIR/.git" ]]; then
    echo "Updating existing ArtCraft-REA clone in '$TARGET_DIR'..."
    retry_cmd git -C "$TARGET_DIR" pull --ff-only
  elif command -v git >/dev/null 2>&1; then
    echo "Cloning ArtCraft-REA into '$TARGET_DIR'..."
    if ! retry_cmd git clone --depth 1 "$REPO_URL" "$TARGET_DIR"; then
      echo "git clone failed; falling back to source archive download with retries..." >&2
      if ! retry_cmd download_and_extract_tar "$TARGET_DIR"; then
        if [[ -f "$SCRIPT_DIR/SKILL.md" && -f "$SCRIPT_DIR/rust-core/Cargo.toml" ]]; then
          echo "Network download failed; using local checkout fallback '$SCRIPT_DIR'..." >&2
          copy_local_repo "$SCRIPT_DIR" "$TARGET_DIR"
        else
          echo "error: Failed to download ArtCraft-REA after retries. Clone manually or set ARTCRAFT_LOCAL_REPO=/path/to/ArtCraft-REA." >&2
          exit 1
        fi
      fi
    fi
  else
    echo "Downloading ArtCraft-REA archive into '$TARGET_DIR'..."
    if ! retry_cmd download_and_extract_tar "$TARGET_DIR"; then
      echo "error: Archive download failed after retries. Clone manually or set ARTCRAFT_LOCAL_REPO=/path/to/ArtCraft-REA." >&2
      exit 1
    fi
  fi
fi

if [[ "$AGENT" == "cursor" && -f "$TARGET_DIR/adapters/cursor/artcraft-rea.mdc" ]]; then
  mkdir -p ".cursor/rules"
  cp "$TARGET_DIR/adapters/cursor/artcraft-rea.mdc" ".cursor/rules/artcraft-rea.mdc"
  echo "Installed Cursor rule -> .cursor/rules/artcraft-rea.mdc"
fi

if [[ "$WITH_AGENTS_MD" == "1" && -f "$TARGET_DIR/templates/AGENTS.md" && ! -f "AGENTS.md" ]]; then
  cp "$TARGET_DIR/templates/AGENTS.md" "AGENTS.md"
  echo "Installed clean-room firewall -> ./AGENTS.md"
fi

if command -v cargo >/dev/null 2>&1; then
  echo "Building rust-core binaries..."
  cargo build --manifest-path "$TARGET_DIR/rust-core/Cargo.toml" --workspace
else
  echo "warning: 'cargo' not found in PATH; install Rust via https://rustup.rs/ then run cargo build --manifest-path $TARGET_DIR/rust-core/Cargo.toml --workspace" >&2
fi

PY_BIN="python3"
if ! command -v "$PY_BIN" >/dev/null 2>&1; then
  PY_BIN="python"
fi

if command -v "$PY_BIN" >/dev/null 2>&1; then
  if "$PY_BIN" -m pip install -e "$TARGET_DIR/python-bridge" >/dev/null 2>&1; then
    echo "Installed Python bridge CLI (artcraft-rea)."
  else
    echo "Using zero-dependency PYTHONPATH mode: PYTHONPATH=$TARGET_DIR/python-bridge/src $PY_BIN -m artcraft_rea --help"
  fi
fi

echo "ArtCraft-REA installed cleanly at: $TARGET_DIR (agent=$AGENT)"
echo "Skill playbook: $TARGET_DIR/SKILL.md"
