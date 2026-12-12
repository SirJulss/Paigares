#!/usr/bin/env bash
# Make the key the Android app is signed with, once, and show how to give it to GitHub Actions.
# Keep the .jks file and its password safe: with a different key, a new APK only installs after
# the old app is removed (and its notebooks with it, unless they are synced).
set -euo pipefail
out="${1:-paigares-android.jks}"
[ -e "$out" ] && { echo "$out exists already" >&2; exit 1; }
pw="$(openssl rand -hex 16)"
keytool -genkeypair -keystore "$out" -storetype JKS -alias paigares -keyalg RSA -keysize 4096 \
  -validity 36500 -storepass "$pw" -keypass "$pw" -dname "CN=Paigares" >/dev/null
chmod 600 "$out"
echo "Made $out. Its password: $pw"
echo
echo "With the GitHub command line, in this repository:"
echo "  base64 -w0 $out | gh secret set ANDROID_KEYSTORE_BASE64"
echo "  gh secret set ANDROID_KEYSTORE_PASSWORD --body '$pw'"
echo "  gh secret set ANDROID_KEY_ALIAS --body paigares"
