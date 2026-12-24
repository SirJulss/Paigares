#!/usr/bin/env bash
# Builds the llama-server that the Linux packages bring along, for any x86_64 processor.
#
#   bash .github/scripts/llama-server/build.sh [OUT]      OUT: target/llama-server
#
# test-build.yml and release.yml call it before `tauri build`, and crates/app/tauri.llama.json puts
# OUT into the packages as /usr/lib/<product>/llama/. OUT then holds llama-server, the libraries it
# needs, one CPU backend per generation of processors and LICENSES.txt, stripped and without links.
#
# - The commit is the one of models/manifest.toml ([runtime] llama_cpp_commit), fetched by its full
#   hash. LLAMA_CPP_REPO names another repository to fetch it from, for example a local clone; the
#   hash decides what is built either way.
# - No -march=native: ggml picks the best of the CPU backends when the server starts, as in the
#   official images (.devops/cpu.Dockerfile there).
# - Left out on purpose: TLS and downloads (the models come through the app, --offline), the web UI
#   (its build would download it), starting other programs (LLAMA_SUBPROCESS: the shell tools, the
#   router and ffmpeg) and OpenMP (ggml's own threads need no libgomp). What stays is glibc,
#   libstdc++ and libgcc.
# - The libraries carry an RPATH of $ORIGIN, not a RUNPATH: a LD_LIBRARY_PATH with another
#   llama.cpp in it does not reach them.
#
# Needs git, cmake, a C++ compiler from GCC 11 on and binutils. JOBS sets the number of jobs.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
out="${1:-$root/target/llama-server}"
repo="${LLAMA_CPP_REPO:-https://github.com/ggml-org/llama.cpp}"

die() {
  echo "::error::llama-server: $*" >&2
  exit 1
}

commit="$(sed -n 's/^llama_cpp_commit = "\([0-9a-f]\{40\}\)"$/\1/p' "$root/models/manifest.toml")"
[ "${#commit}" = 40 ] || die "models/manifest.toml names no llama_cpp_commit"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
src="$work/llama.cpp"

echo "llama.cpp $commit from $repo"
git init --quiet "$src"
git -C "$src" fetch --quiet --depth 1 "$repo" "$commit"
git -C "$src" checkout --quiet --detach FETCH_HEAD
[ "$(git -C "$src" rev-parse HEAD)" = "$commit" ] || die "$repo gave another commit than $commit"

# The licences below are of these libraries. A new one has to pass CLAUDE.md §6 first.
vendored="$(find "$src/vendor" -mindepth 1 -maxdepth 1 -type d -printf '%f\n' | LC_ALL=C sort | tr '\n' ' ')"
[ "$vendored" = "cpp-httplib hash miniaudio nlohmann sheredom wuffs " ] ||
  die "llama.cpp brings other libraries than before ($vendored): check their licences, here and in licenses/extra.toml"

ldflags='-Wl,--disable-new-dtags,-z,relro,-z,now'
cflags="-ffile-prefix-map=$work/=" # the build directory stays out of the binaries
cmake -S "$src" -B "$work/build" \
  -DCMAKE_BUILD_TYPE=Release \
  -DBUILD_SHARED_LIBS=ON \
  -DGGML_NATIVE=OFF \
  -DGGML_BACKEND_DL=ON \
  -DGGML_CPU_ALL_VARIANTS=ON \
  -DGGML_OPENMP=OFF \
  -DGGML_CCACHE=OFF \
  -DLLAMA_OPENSSL=OFF \
  -DLLAMA_SUBPROCESS=OFF \
  -DLLAMA_BUILD_UI=OFF \
  -DLLAMA_USE_PREBUILT_UI=OFF \
  -DLLAMA_BUILD_APP=OFF \
  -DLLAMA_BUILD_TESTS=OFF \
  -DLLAMA_BUILD_EXAMPLES=OFF \
  -DCMAKE_BUILD_WITH_INSTALL_RPATH=ON \
  "-DCMAKE_INSTALL_RPATH=\$ORIGIN" \
  "-DCMAKE_C_FLAGS=$cflags" \
  "-DCMAKE_CXX_FLAGS=$cflags" \
  "-DCMAKE_EXE_LINKER_FLAGS=$ldflags" \
  "-DCMAKE_SHARED_LINKER_FLAGS=$ldflags" \
  "-DCMAKE_MODULE_LINKER_FLAGS=$ldflags" >"$work/cmake.log" || {
  cat "$work/cmake.log"
  die "cmake failed"
}
cmake --build "$work/build" --target llama-server --parallel "${JOBS:-$(nproc)}"

# Copies a file and the libraries of ours that it needs, under the names the loader asks for.
collect() {
  local need
  [ ! -e "$out/$1" ] || return 0
  cp -L "$work/build/bin/$1" "$out/$1"
  for need in $(objdump -p "$out/$1" | awk '$1 == "NEEDED" { print $2 }'); do
    [ ! -e "$work/build/bin/$need" ] || collect "$need"
  done
}

rm -rf "$out"
mkdir -p "$out"
collect llama-server
for backend in "$work"/build/bin/libggml-cpu-*.so; do collect "${backend##*/}"; done
strip --strip-unneeded "$out"/*
chmod 755 "$out/llama-server"
chmod 644 "$out"/*.so*
if grep -lF "$work" "$out"/*; then die "the build directory shows in the files above"; fi

# The licence texts, word for word from the sources. A piece that is no longer where it was stops
# the build.
piece() { # TITLE FILE FIRST LAST: the lines of FILE from the one matching FIRST to the next LAST
  local text
  text="$(sed -n "\\|$3|,\\|$4|p" "$src/$2" | sed "\\|$4|q")"
  grep -q "$4" <<<"$text" || die "no licence text in $2"
  heading "$1" "$2"
  printf '%s\n' "$text"
}
whole() { # TITLE FILE
  [ -s "$src/$2" ] || die "no licence text in $2"
  heading "$1" "$2"
  cat "$src/$2"
}
heading() { printf '\n\n==== %s (%s)\n\n' "$1" "$2"; }
{
  echo "llama-server and the libraries next to it are llama.cpp, commit $commit,"
  echo "https://github.com/ggml-org/llama.cpp, unmodified. These parts are compiled in."
  whole "llama.cpp and ggml: MIT" LICENSE
  piece "llamafile sgemm: MIT" ggml/src/ggml-cpu/llamafile/sgemm.cpp '^// Copyright 2024 Mozilla' '^// SOFTWARE\.$'
  piece "YaRN rope scaling: MIT, the text as above" ggml/src/ggml-cpu/ops.cpp '^// YaRN algorithm' '^// MIT licensed'
  whole "cpp-httplib: MIT" vendor/cpp-httplib/LICENSE
  whole "JSON for Modern C++: MIT" licenses/LICENSE-jsonhpp
  heading "Further copyright lines of JSON for Modern C++: MIT" vendor/nlohmann/json.hpp
  sed -n 's/^.*SPDX-FileCopyrightText: /Copyright (c) /p' "$src/vendor/nlohmann/json.hpp" | LC_ALL=C sort -u
  whole "Wuffs: MIT or Apache-2.0, used under MIT" vendor/wuffs/LICENSE
  piece "miniaudio: Unlicense or MIT-0, used under MIT-0" vendor/miniaudio/miniaudio.h '^ALTERNATIVE 2 - MIT No Attribution' '^SOFTWARE\.$'
  whole "xxHash: BSD-2-Clause" vendor/hash/xxhash/LICENSE
  whole "rotate-bits: MIT" vendor/hash/rotate-bits/LICENSE.md
  piece "SHA-1: public domain" vendor/hash/sha1/sha1.c '^SHA-1 in C$' '^100% Public Domain$'
  whole "SHA-256: public domain" vendor/hash/sha256/LICENSE
  piece "base64.hpp: Unlicense" common/base64.hpp '^This is free and unencumbered' '^For more information'
  heading "Tables made from the Unicode Character Database: Unicode-3.0" src/unicode-data.cpp
  cat "$here/LICENSE-unicode"
} >"$out/LICENSES.txt"
# The same text is in THIRD_PARTY_NOTICES.md, which is made from this file (cargo xtask licenses).
diff -u "$root/licenses/texts/llama-server.txt" "$out/LICENSES.txt" ||
  die "the licence texts differ from licenses/texts/llama-server.txt: compare them (CLAUDE.md §6), copy the new ones there and run cargo xtask licenses"

du -sh "$out" | cut -f1 | sed 's/^/Installed size: /'
