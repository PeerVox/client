# Docker Development Environment for Backspace Client RS

This document describes the Docker-based development environment setup for the Backspace Tauri migration project.

## Overview

Two independent development containers will be created:
- `backspace-dev-claude`: For Claude Code (frontend, Tauri integration, tests)
- `backspace-dev-codex`: For Codex (backend Rust, IPC, security, packaging)

Both share a common base image with all required dependencies for building and testing Tauri applications.

## Base Image Requirements

### System Dependencies (Debian 12)
- Rust toolchain (rustc 1.85+, cargo)
- Node.js LTS (22.x) and pnpm
- Tauri CLI v2
- Build-essential, pkg-config
- GTK3, GLib, WebKitGTK 4.1
- D-Bus development libraries
- Keyring libraries (libdbus, libsecret)
- Xvfb for graphical testing
- Testing tools (playwright, vitest dependencies)

### Rust Dependencies
- Workspace crates compilation
- cargo-audit
- cargo-clippy, cargo-fmt
- tauri-build, tauri-cli

### Frontend Dependencies
- React 18, Vite 8, TypeScript 5.7
- TailwindCSS 3.4
- LiveKit components
- Tauri API v2

## Container Setup

### Volume Mounts (per container)
- `/workspace`: Shared project source (read-write)
- `/home/claude/.cargo` or `/home/codex/.cargo`: Isolated Rust cache
- `/home/claude/.npm` or `/home/codex/.npm`: Isolated npm cache
- `/target`: Build artifacts (isolated per agent)

### Resource Limits
- CPU: 4 cores max (to avoid impacting local LLM)
- RAM: 8GB max
- No GPU P100 access for builds

### Network
- Host networking allowed for development servers
- Port 1420 (Vite dev server) exposed per container

## Usage

### Building Tauri App
```bash
# Inside container
cd /workspace
cargo build --workspace
cargo tauri build
```

### Testing
```bash
# Frontend tests
cd frontend
pnpm test

# Integration tests
cargo test --workspace

# Graphical tests with Xvfb
Xvfb :99 -screen 0 1920x1080x24 &
export DISPLAY=:99
cargo tauri dev
```

### Keyring Testing (Linux)
```bash
# Requires D-Bus session bus
dbus-daemon --session --address=unix:path=/tmp/dbus-session &
export DBUS_SESSION_BUS_ADDRESS=unix:path=/tmp/dbus-session

# Test keyring operations
cargo test --package bs-secrets
```

## Constraints

1. **No privileged containers**
2. **No Docker socket mount** inside containers
3. **No full HOME mount** (isolated caches only)
4. **No infrastructure changes**
5. **No agent permission bypass**

## Admin Intervention Required

The following commands require admin access (run once by user):

```bash
# Add user to docker group
sudo usermod -aG docker ai

# Restart Docker service (if needed)
sudo systemctl restart docker

# Verify Docker access
docker ps
```

After adding to docker group, logout and login again or run `newgrp docker`.

## Version Control

All Dockerfiles and scripts must be versioned in the repository:
- `docker/Dockerfile.base`: Base image definition
- `docker/Dockerfile.claude`: Claude-specific container
- `docker/Dockerfile.codex`: Codex-specific container
- `docker/build-images.sh`: Build script
- `docker/run-container.sh`: Container launcher

## Next Steps

1. Create Dockerfile structure
2. Build base image
3. Create agent-specific containers
4. Test compilation and testing workflows
5. Document usage in ORCHESTRATION.md