#!/usr/bin/env bash
# Copies the app out of a disk image, checks its signature, and opens it.
# Opening the app does not open the microphone.
set -euo pipefail

work="$(mktemp -d)"
pid=
cleanup() {
  if [ -n "$pid" ]; then kill "$pid" 2>/dev/null || true; fi
  hdiutil detach "$work/image" -quiet 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT

hdiutil attach "$1" -nobrowse -readonly -mountpoint "$work/image" -quiet
app="$work/Patient Side Scribe.app"
ditto "$work/image/Patient Side Scribe.app" "$app"

# A broken seal makes macOS call a downloaded app damaged.
codesign --verify --deep --strict "$app"
codesign --display --entitlements - --xml "$app" 2>/dev/null |
  grep -q com.apple.security.device.audio-input

"$app/Contents/MacOS/patient-side-scribe" &
pid=$!
for _ in {1..10}; do
  sleep 1
  kill -0 "$pid"
done
echo "The app opened and stayed open."
