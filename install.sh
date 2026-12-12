#!/usr/bin/env bash
# Install Kladde: system packages, llama.cpp (with Vulkan where possible), the models, a menu entry.
#
#   ./install.sh              everything, asks before using sudo
#   ./install.sh --small      smaller models (~3 GB instead of ~5 GB, for 8 GB of RAM)
#   ./install.sh --cpu        build llama.cpp without Vulkan
#   ./install.sh --no-tex     without TeX Live (no PDF export; .tex still works)
#   ./install.sh --no-packages / --no-models / --yes
#   ./install.sh --uninstall  remove the launcher and llama.cpp (notebooks and models stay)
#
# For CachyOS/Arch, Fedora and Debian/Ubuntu. Kladde itself stays in this folder.
set -euo pipefail

# The llama.cpp commit Kladde was tested with. LLAMA_CPP_REF=master ./install.sh takes the newest.
LLAMA_CPP_REF="${LLAMA_CPP_REF:-e73bdeb3436c60a96ed02f8649078298ee5deea1}"
LLAMA_CPP_REPO="https://github.com/ggml-org/llama.cpp"

APP_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}/kladde"
LLAMA_DIR="$DATA/llama.cpp"
BIN_DIR="$HOME/.local/bin"
APPS_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICON_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"

YES=0 GPU=1 TEX=1 PACKAGES=1 MODELS=1 SIZE=() UNINSTALL=0
for a in "$@"; do
  case "$a" in
    -y|--yes) YES=1 ;;
    --cpu) GPU=0 ;;
    --no-tex) TEX=0 ;;
    --no-packages) PACKAGES=0 ;;
    --no-models) MODELS=0 ;;
    --small|--klein) SIZE=(--small) ;;  # --klein: the German version's name
    --standard) SIZE=(--size standard) ;;
    --uninstall) UNINSTALL=1 ;;
    -h|--help) sed -n '2,11p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "Unknown option: $a (see --help)" >&2; exit 2 ;;
  esac
done

say()  { printf '\n\033[1;36m==>\033[0m \033[1m%s\033[0m\n' "$*"; }
note() { printf '    %s\n' "$*"; }
warn() { printf '\033[1;33m  ! %s\033[0m\n' "$*" >&2; }
have() { command -v "$1" >/dev/null 2>&1; }
ask() {
  [ "$YES" = 1 ] && return 0
  local r; read -r -p "    $1 [Y/n] " r || true
  case "${r,,}" in ""|y|yes|j|ja) return 0 ;; *) return 1 ;; esac
}
as_root() { if [ "$(id -u)" = 0 ]; then "$@"; else sudo "$@"; fi; }

# ------------------------------------------------------------------ uninstall
if [ "$UNINSTALL" = 1 ]; then
  say "Removing the launcher, the icon and llama.cpp"
  rm -fv "$BIN_DIR/kladde" "$APPS_DIR/kladde.desktop" "$ICON_DIR/kladde.svg"
  rm -rf "$LLAMA_DIR" "$DATA/window" "$DATA/fenster" "$DATA/logs"  # fenster: the window's old name
  have update-desktop-database && update-desktop-database -q "$APPS_DIR" || true
  note "Kept: notebooks (~/Kladde), models ($DATA/models), settings (~/.config/kladde)."
  note "Delete them by hand if you no longer need them."
  exit 0
fi

# ------------------------------------------------------------------ which system
. /etc/os-release 2>/dev/null || true
FAMILY=""
for id in ${ID:-} ${ID_LIKE:-}; do
  case "$id" in
    arch|cachyos|endeavouros|manjaro) FAMILY=arch; break ;;
    fedora|rhel|centos) FAMILY=fedora; break ;;
    debian|ubuntu|linuxmint|pop) FAMILY=debian; break ;;
  esac
done

has_chromium() {
  for b in chromium chromium-browser google-chrome-stable google-chrome brave brave-browser \
           microsoft-edge-stable vivaldi-stable vivaldi; do have "$b" && return 0; done
  return 1
}

packages() {
  local base=() vk=() tex=() browser=()
  case "$FAMILY" in
    arch)
      base=(python git cmake base-devel)
      vk=(vulkan-headers vulkan-icd-loader shaderc spirv-headers)
      tex=(texlive-basic texlive-latex texlive-latexrecommended texlive-fontsrecommended texlive-pictures
           texlive-langgerman texlive-luatex texlive-binextra)
      browser=(chromium) ;;
    fedora)
      base=(python3 git cmake gcc-c++ make)
      vk=(vulkan-headers vulkan-loader-devel glslc spirv-headers-devel)
      tex=(texlive-scheme-basic texlive-collection-latexrecommended texlive-collection-fontsrecommended
           texlive-collection-pictures texlive-collection-langgerman texlive-collection-luatex latexmk)
      browser=(chromium) ;;
    debian)
      base=(python3 git cmake build-essential)
      vk=(libvulkan-dev glslc spirv-headers)
      tex=(texlive-latex-recommended texlive-fonts-recommended texlive-pictures texlive-lang-german
           texlive-luatex latexmk lmodern)
      browser=(chromium) ;;
  esac
  local want=("${base[@]}")
  [ "$GPU" = 1 ] && want+=("${vk[@]}")
  [ "$TEX" = 1 ] && want+=("${tex[@]}")
  has_chromium || want+=("${browser[@]}")
  printf '%s\n' "${want[@]}"
}

install_packages() {
  mapfile -t pk < <(packages)
  say "System packages (${FAMILY})"
  note "${pk[*]}"
  if ! ask "Install them with sudo?"; then note "skipped"; return; fi
  case "$FAMILY" in
    arch) as_root pacman -S --needed --noconfirm "${pk[@]}" ;;
    fedora) as_root dnf install -y "${pk[@]}" ;;
    debian)
      as_root apt-get update -q
      # chromium is a snap on Ubuntu; leave it out quietly if apt cannot have it
      if ! as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y -q "${pk[@]}"; then
        warn "Trying again without chromium (on Ubuntu it is a snap: sudo snap install chromium)"
        mapfile -t pk < <(printf '%s\n' "${pk[@]}" | grep -vx chromium)
        as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y -q "${pk[@]}"
      fi ;;
  esac
}

# ------------------------------------------------------------------ llama.cpp
vulkan_ready() {
  have glslc && { [ -f /usr/include/vulkan/vulkan.h ] || [ -n "${VULKAN_SDK:-}" ]; }
}

build_llama() {
  say "Building llama.cpp (${LLAMA_CPP_REF:0:12})"
  mkdir -p "$LLAMA_DIR"
  if [ ! -d "$LLAMA_DIR/.git" ]; then
    git -C "$LLAMA_DIR" init -q
    git -C "$LLAMA_DIR" remote add origin "$LLAMA_CPP_REPO"
  fi
  git -C "$LLAMA_DIR" fetch -q --depth 1 origin "$LLAMA_CPP_REF"
  git -C "$LLAMA_DIR" checkout -q --force FETCH_HEAD

  local flags=(-DCMAKE_BUILD_TYPE=Release -DGGML_NATIVE=ON -DBUILD_SHARED_LIBS=OFF
               -DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF -DLLAMA_CURL=OFF)
  local jobs; jobs="$(nproc 2>/dev/null || echo 4)"
  if [ "$GPU" = 1 ] && vulkan_ready; then
    note "with Vulkan (the GPU, also one built into the processor). Compiling the shaders takes a few minutes."
    if cmake -S "$LLAMA_DIR" -B "$LLAMA_DIR/build" "${flags[@]}" -DGGML_VULKAN=ON >"$DATA/build.log" 2>&1 \
       && cmake --build "$LLAMA_DIR/build" --target llama-server -j "$jobs" >>"$DATA/build.log" 2>&1; then
      note "done: $LLAMA_DIR/build/bin/llama-server"
      return
    fi
    warn "The Vulkan build failed (see $DATA/build.log), building for the CPU"
    rm -rf "$LLAMA_DIR/build"
  elif [ "$GPU" = 1 ]; then
    warn "Vulkan development files missing (glslc, vulkan.h): building for the CPU"
  fi
  cmake -S "$LLAMA_DIR" -B "$LLAMA_DIR/build" "${flags[@]}" -DGGML_VULKAN=OFF >"$DATA/build.log" 2>&1
  cmake --build "$LLAMA_DIR/build" --target llama-server -j "$jobs" >>"$DATA/build.log" 2>&1 \
    || { warn "The build failed, see $DATA/build.log"; exit 1; }
  note "done (CPU): $LLAMA_DIR/build/bin/llama-server"
}

# ------------------------------------------------------------------ starter
install_starter() {
  say "Launcher and menu entry"
  mkdir -p "$BIN_DIR" "$APPS_DIR" "$ICON_DIR"
  cat >"$BIN_DIR/kladde" <<EOF
#!/bin/sh
exec python3 "$APP_DIR/kladde.py" "\$@"
EOF
  chmod +x "$BIN_DIR/kladde"
  cp "$APP_DIR/static/icon.svg" "$ICON_DIR/kladde.svg"
  sed "s|@KLADDE@|$BIN_DIR/kladde|" "$APP_DIR/kladde.desktop" >"$APPS_DIR/kladde.desktop"
  have update-desktop-database && update-desktop-database -q "$APPS_DIR" || true
  have gtk-update-icon-cache && gtk-update-icon-cache -q -t "${ICON_DIR%/scalable/apps}" 2>/dev/null || true
  note "$BIN_DIR/kladde, menu entry “Kladde”"
  case ":$PATH:" in *":$BIN_DIR:"*) ;; *) note "($BIN_DIR is not in PATH; the menu entry works anyway)" ;; esac
}

# ------------------------------------------------------------------ go
mkdir -p "$DATA"
if [ "$PACKAGES" = 1 ]; then
  if [ -n "$FAMILY" ]; then install_packages
  else warn "Unknown distribution (${ID:-?}). Needed: python3, git, cmake, a C++ compiler; for Vulkan glslc and the Vulkan and SPIR-V headers; TeX Live with LuaLaTeX and latexmk; a Chromium-based browser."
  fi
fi
for t in python3 git cmake; do have "$t" || { warn "$t is missing"; exit 1; }; done

if [ -x "$LLAMA_DIR/build/bin/llama-server" ] && ! ask "llama.cpp is already built. Build it again?"; then
  note "keeping $LLAMA_DIR/build/bin/llama-server"
else
  build_llama
fi

install_starter

if [ "$MODELS" = 1 ]; then
  say "Downloading the recognition models"
  python3 "$APP_DIR/kladde.py" setup --llama-server "$LLAMA_DIR/build/bin/llama-server" "${SIZE[@]}"
else
  python3 "$APP_DIR/kladde.py" check || true
fi
[ "$GPU" = 0 ] && python3 - "$APP_DIR" <<'EOF'
import sys; sys.path.insert(0, sys.argv[1])
import kladde
cfg = kladde.load_config(); cfg["gpu"] = False; kladde.save_config(cfg)
EOF

say "Done. Start Kladde from the menu or with: kladde"
