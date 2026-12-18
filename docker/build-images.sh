#!/bin/bash
set -euo pipefail

# Build Docker images for Backspace development environments
# Usage: ./docker/build-images.sh

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"

echo "=== Building Docker development environments ==="
echo "Project root: $PROJECT_ROOT"

# Build base image
echo ""
echo "[1/3] Building base image..."
docker build \
    -f "$SCRIPT_DIR/Dockerfile.base" \
    -t backspace-dev-base:latest \
    "$SCRIPT_DIR"

# Build Claude container
echo ""
echo "[2/3] Building Claude container..."
docker build \
    -f "$SCRIPT_DIR/Dockerfile.claude" \
    -t backspace-dev-claude:latest \
    "$SCRIPT_DIR"

# Build Codex container
echo ""
echo "[3/3] Building Codex container..."
docker build \
    -f "$SCRIPT_DIR/Dockerfile.codex" \
    -t backspace-dev-codex:latest \
    "$SCRIPT_DIR"

echo ""
echo "=== Build complete ==="
echo "Images available:"
docker images | grep backspace-dev || true

echo ""
echo "To start a container:"
echo "  ./docker/run-container.sh claude"
echo "  ./docker/run-container.sh codex"