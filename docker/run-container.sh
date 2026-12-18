#!/bin/bash
set -euo pipefail

# Run Docker container for Backspace development
# Usage: ./docker/run-container.sh [claude|codex]

AGENT="${1:-claude}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"

if [[ "$AGENT" != "claude" && "$AGENT" != "codex" ]]; then
    echo "Error: Agent must be 'claude' or 'codex'"
    echo "Usage: $0 [claude|codex]"
    exit 1
fi

echo "=== Starting $AGENT development container ==="
echo "Project root: $PROJECT_ROOT"
echo "Container: backspace-dev-$AGENT"

# Create cache directories if they don't exist
CACHE_DIR="$PROJECT_ROOT/.docker-cache/$AGENT"
mkdir -p "$CACHE_DIR/cargo" "$CACHE_DIR/npm" "$CACHE_DIR/target"

# Run container with:
# - Project source mounted read-write
# - Isolated cache directories
# - Resource limits (4 CPU, 8GB RAM)
# - Host networking for dev servers
# - No privileged mode
# - No Docker socket mount

docker run -it --rm \
    --name "backspace-dev-$AGENT" \
    --cpus 4 \
    --memory 8g \
    --network host \
    --user "$(id -u):$(id -g)" \
    -v "$PROJECT_ROOT:/workspace:rw" \
    -v "$CACHE_DIR/cargo:/home/$AGENT/.cargo:rw" \
    -v "$CACHE_DIR/npm:/home/$AGENT/.npm:rw" \
    -v "$CACHE_DIR/target:/target:rw" \
    -e "AGENT_NAME=$AGENT" \
    -e "DISPLAY=:99" \
    "backspace-dev-$AGENT:latest" \
    /bin/bash

echo ""
echo "Container stopped."