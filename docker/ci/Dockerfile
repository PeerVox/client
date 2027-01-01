# Image des jobs Linux de la CI (ci.yml, voice-engine.yml, release.yml) : les
# paquets système y sont déjà installés au lieu de l'être à chaque job.
#
# Toute dépendance système de ces jobs s'ajoute ici. Le tag de l'image est
# l'empreinte de ce fichier (ci-image.yml) : une modification produit une
# nouvelle image, construite avant les jobs qui l'utilisent.
#
# Rust n'est pas inclus : le canal `stable` de rust-toolchain.toml doit rester
# à jour, les jobs l'installent eux-mêmes.

# Debian 12 : la glibc la plus ancienne prise en charge par les paquets et le moteur vocal.
FROM node:22-bookworm

# libwebrtc (moteur vocal) est livrée avec la libc++ de Chromium, qui exige clang >= 21.
ENV CLANG_VERSION=22
ARG LLVM_KEY_SHA256=8b2a587ffd672c4687e7581dad4b2f6c1bb2ad6b480cd9771ba2ff48e0b8c75d

# Paquets : outils communs ; clang et capture vidéo du moteur vocal (VA-API, X11) ;
# WebKitGTK du shell Tauri ; GStreamer ; outils des paquets de release (AppImage, rpm).
RUN set -eux; \
    curl -fsSL -o /etc/apt/trusted.gpg.d/llvm.asc https://apt.llvm.org/llvm-snapshot.gpg.key; \
    echo "$LLVM_KEY_SHA256  /etc/apt/trusted.gpg.d/llvm.asc" | sha256sum -c; \
    echo "deb https://apt.llvm.org/bookworm/ llvm-toolchain-bookworm-$CLANG_VERSION main" \
      > /etc/apt/sources.list.d/llvm.list; \
    apt-get update; \
    DEBIAN_FRONTEND=noninteractive apt-get install --no-install-recommends -y \
      build-essential cmake perl curl file patch pkg-config libssl-dev libdbus-1-dev \
      "clang-$CLANG_VERSION" libva-dev libdrm-dev libgbm-dev libx11-dev libxext-dev \
      libxfixes-dev libxdamage-dev libxrandr-dev libxcomposite-dev \
      libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev \
      libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev libgstreamer-plugins-bad1.0-dev \
      gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad \
      gstreamer1.0-nice gstreamer1.0-pipewire \
      patchelf rpm xdg-utils; \
    rm -rf /var/lib/apt/lists/*
