# The image a codespace of Harness starts from (.devcontainer/devcontainer.json), published as
# ghcr.io/ai-centurion/harness-dev by .github/workflows/devcontainer-image.yml, so a codespace starts with everything
# installed. The same tools scripts/cloud-build.sh installs when they are missing.
FROM mcr.microsoft.com/devcontainers/base:noble

# Tauri's Linux build (WebKitGTK and the rest, as in check.yml), Xvfb for the hidden window, tmux and gh for the
# copy's workers, and Node.js for the front end and Claude Code.
RUN curl -fsSL https://deb.nodesource.com/setup_26.x | bash - \
 && apt-get install -y --no-install-recommends \
      libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev \
      build-essential pkg-config libssl-dev \
      xvfb xauth tmux gh nodejs \
 && npm install -g @anthropic-ai/claude-code \
 && rm -rf /var/lib/apt/lists/*

USER vscode
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
ENV PATH="/home/vscode/.cargo/bin:${PATH}"
