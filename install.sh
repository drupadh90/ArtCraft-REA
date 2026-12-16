#!/usr/bin/env bash
set -euo pipefail

REPO_URL="https://github.com/drupadh90/ArtCraft-REA.git"
ARCHIVE_URL="https://github.com/drupadh90/ArtCraft-REA/archive/refs/heads/main.tar.gz"
TARGET_DIR="${1:-${ARTCRAFT_SKILL_DIR:-.agents/skills/artcraft-rea}}"

if [ -d "$TARGET_DIR/.git" ]; then
    echo "Updating existing ArtCraft-REA installation in $TARGET_DIR..."
    git -C "$TARGET_DIR" pull --ff-only
elif command -v git >/dev/null 2>&1; then
    mkdir -p "$(dirname "$TARGET_DIR")"
    echo "Cloning ArtCraft-REA into $TARGET_DIR..."
    git clone --depth 1 "$REPO_URL" "$TARGET_DIR"
else
    echo "Downloading ArtCraft-REA archive into $TARGET_DIR..."
    mkdir -p "$TARGET_DIR"
    curl -fsSL "$ARCHIVE_URL" | tar -xz --strip-components=1 -C "$TARGET_DIR"
fi

if command -v cargo >/dev/null 2>&1; then
    echo "Building Rust core binaries..."
    cargo build --manifest-path "$TARGET_DIR/rust-core/Cargo.toml" --bins
else
    echo "Note: 'cargo' not found on PATH. Install Rust and run: cargo build --manifest-path $TARGET_DIR/rust-core/Cargo.toml --bins"
fi

PYTHON_BIN=""
if command -v python3 >/dev/null 2>&1; then
    PYTHON_BIN="python3"
elif command -v python >/dev/null 2>&1; then
    PYTHON_BIN="python"
fi

if [ -n "$PYTHON_BIN" ]; then
    if ! "$PYTHON_BIN" -m pip install -e "$TARGET_DIR/python-bridge" --quiet 2>/dev/null; then
        echo "Note: pip editable install skipped; run via PYTHONPATH=$TARGET_DIR/python-bridge/src $PYTHON_BIN -m artcraft_rea --help"
    fi
fi

echo "ArtCraft-REA skill ready at: $TARGET_DIR/SKILL.md"
