#!/usr/bin/env bash
# Checks the llama-server inside finished packages, the way the installed app runs it.
#
#   bash .github/scripts/llama-server/check.sh PACKAGE...     .deb, .rpm, .tar.gz or a directory
#
# Unpacks each package and starts what is in it: nothing comes from the build directory. For
# every package it checks that
# - exactly one llama-server is in it, executable, beside its libraries and LICENSES.txt, in the
#   directory `llama` where the app looks, and not on the PATH;
# - the loader finds every library, and outside of that directory only the ones that
#   crates/app/tauri.llama.json declares as dependencies;
# - it runs and is the commit of models/manifest.toml;
# - it finds its CPU backends beside itself, started from another directory;
# - it is not larger than budget row 14 allows (docs/budgets.md, ADR-0052).
#
# Needs dpkg-deb for .deb and bsdtar for .rpm.
set -euo pipefail

root="$(cd "$(dirname "$0")/../../.." && pwd)"
commit="$(sed -n 's/^llama_cpp_commit = "\([0-9a-f]\{40\}\)"$/\1/p' "$root/models/manifest.toml")"
system='^(libc\.so\.6|libm\.so\.6|libstdc\+\+\.so\.6|libgcc_s\.so\.1|ld-linux-x86-64\.so\.2)$'

die() {
  echo "::error::$package: $*" >&2
  exit 1
}

# What a Linux package may weigh to download, in bytes: 50 MB.
limit=50000000

# The size of what comes in, in MB with one digit.
mb() {
  wc -c | awk '{ printf "%.1f", $1 / 1e6 }'
}

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/elsewhere"

[ "$#" -gt 0 ] || {
  echo "usage: check.sh PACKAGE..." >&2
  exit 2
}
n=0
for package in "$@"; do
  n=$((n + 1))
  tree="$work/$n"
  mkdir "$tree"
  case "$package" in
    *.deb) dpkg-deb -x "$package" "$tree" ;;
    *.rpm) bsdtar -xf "$package" -C "$tree" ;;
    *.tar.gz) tar -xzf "$package" -C "$tree" ;;
    *) [ -d "$package" ] || die "not a package"; cp -R "$package" "$tree/llama" ;;
  esac

  mapfile -d '' found < <(find "$tree" -name 'llama-server*' -print0)
  [ "${#found[@]}" = 1 ] || die "${#found[@]} files named llama-server in it, expected one"
  server="${found[0]}"
  dir="$(dirname "$server")"
  [ "$(basename "$dir")" = llama ] || die "llama-server is in $dir, the app looks in <resources>/llama"
  [ -x "$server" ] || die "llama-server is not executable"
  [ -s "$dir/LICENSES.txt" ] || die "LICENSES.txt is missing"
  [ -z "$(find "$dir" -type l)" ] || die "links in $dir: a package may not keep them"

  # No LD_LIBRARY_PATH, as on a device.
  while IFS= read -r -d '' file; do
    libs="$(env -u LD_LIBRARY_PATH ldd "$file")" || die "ldd fails on $(basename "$file")"
    ! grep 'not found' <<<"$libs" || die "$(basename "$file") misses a library"
    for need in $(objdump -p "$file" | awk '$1 == "NEEDED" { print $2 }'); do
      [ -f "$dir/$need" ] || grep -qE "$system" <<<"$need" ||
        die "$(basename "$file") needs $need, which no package declares"
    done
  done < <(find "$dir" -type f ! -name LICENSES.txt -print0)

  # As the supervisor starts it: an absolute path, with nothing around it that could help.
  version="$(cd "$work/elsewhere" && env -i "$server" --version 2>&1)" || die "llama-server --version fails: $version"
  grep -qF "commit ${commit::7}" <<<"$version" || die "is not commit ${commit::7}: $version"
  devices="$(cd "$work/elsewhere" && env -i "$server" --verbose --list-devices 2>&1)" ||
    die "llama-server --list-devices fails: $devices"
  backend="$(grep -o "loaded CPU backend from .*" <<<"$devices")" || die "loads no CPU backend: $devices"
  [ "$(dirname "${backend#loaded CPU backend from }")" = "$dir" ] || die "$backend, which is not beside it"

  # The run says for every package how close it is.
  size=""
  if [ -f "$package" ]; then
    size="$(mb <"$package") MB to download, "
    [ "$(wc -c <"$package")" -le "$limit" ] || die "${size}the limit is $((limit / 1000000)) MB (docs/budgets.md, row 14)"
  fi
  echo "::notice::$(basename "$package"): ${size}llama-server ${commit::7} is" \
    "$(tar -C "$dir" -cz . | mb) MB of it (gzip), $(du -sm "$dir" | cut -f1) MiB installed;" \
    "on this processor it takes $(basename "$backend")"
done
