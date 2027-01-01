#!/usr/bin/env bash
# Copies the app out of a disk image, checks its signature, opens it, and
# verifies that neither the app nor its WebKit helpers send external traffic.
# Opening the app does not open the microphone.
set -euo pipefail

work="$(mktemp -d)"
pid=
nettop_pid=
cleanup() {
  if [ -n "$pid" ]; then kill "$pid" 2>/dev/null || true; fi
  if [ -n "$nettop_pid" ]; then kill "$nettop_pid" 2>/dev/null || true; fi
  hdiutil detach "$work/image" -quiet 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT

collect_descendants() {
  local parent="$1"
  local child
  for child in $(pgrep -P "$parent" 2>/dev/null || true); do
    echo "$child"
    collect_descendants "$child"
  done
}

hdiutil attach "$1" -nobrowse -readonly -mountpoint "$work/image" -quiet
app="$work/Patient Side Scribe.app"
ditto "$work/image/Patient Side Scribe.app" "$app"

# A broken seal makes macOS call a downloaded app damaged.
codesign --verify --deep --strict "$app"
codesign --display --entitlements - --xml "$app" 2>/dev/null |
  grep -q com.apple.security.device.audio-input

# Snapshot any pre-existing WebKit XPC helpers before launching the app.
pgrep -f 'com\.apple\.WebKit\.' 2>/dev/null | sort -u > "$work/webkit-before.pids" || true
: > "$work/watched.pids"

# Watch non-loopback network traffic per process for a fixed sample window so
# nettop exits cleanly and flushes all buffered CSV samples.
samples=25
nettop -P -L "$samples" -n -x -t external -s 1 -J bytes_in,bytes_out > "$work/nettop.csv" 2>"$work/nettop.err" &
nettop_pid=$!
sleep 1

# Positive control: prove nettop and our PID matcher detect known external traffic.
/usr/bin/python3 -c "import socket, ssl, time; ctx = ssl.create_default_context(); raw = socket.create_connection(('github.com', 443), timeout=10); s = ctx.wrap_socket(raw, server_hostname='github.com'); s.sendall(b'HEAD / HTTP/1.1\r\nHost: github.com\r\nConnection: close\r\n\r\n'); s.recv(1); time.sleep(2); s.close()" &
canary_pid=$!
echo "$canary_pid" > "$work/canary.pid"
wait "$canary_pid"

"$app/Contents/MacOS/patient-side-scribe" &
pid=$!
echo "$pid" >> "$work/watched.pids"

for _ in {1..10}; do
  sleep 1
  kill -0 "$pid"
  kill -0 "$nettop_pid"
  collect_descendants "$pid" >> "$work/watched.pids"
  pgrep -f 'com\.apple\.WebKit\.' 2>/dev/null |
    grep -vxFf "$work/webkit-before.pids" >> "$work/watched.pids" || true
done
echo "The app opened and stayed open."

kill "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
pid=

if ! wait "$nettop_pid"; then
  echo "nettop exited with an error:" >&2
  cat "$work/nettop.err" >&2
  exit 1
fi
nettop_pid=

sample_count="$(grep -c '^,bytes_in,bytes_out,' "$work/nettop.csv" || true)"
if [ "$sample_count" -lt "$samples" ]; then
  echo "nettop recorded only $sample_count of $samples samples:" >&2
  cat "$work/nettop.err" >&2
  exit 1
fi

find_external_traffic() {
  local pid_file="$1"
  awk -F',' '
    NR == FNR { watched[$1] = 1; next }
    $1 ~ /\.[0-9]+$/ {
      n = split($1, parts, ".")
      proc_pid = parts[n]
      bytes_in = $2 + 0
      bytes_out = $3 + 0
      if ((proc_pid in watched) && (bytes_in > 0 || bytes_out > 0)) {
        print $0
        found = 1
      }
    }
    END { exit found ? 0 : 1 }
  ' "$pid_file" "$work/nettop.csv"
}

if ! find_external_traffic "$work/canary.pid" > /dev/null; then
  echo "nettop canary (PID $canary_pid) was not detected in nettop output." >&2
  exit 1
fi

sort -u "$work/watched.pids" -o "$work/watched.pids"
watched_count="$(wc -l < "$work/watched.pids" | tr -d ' ')"

set +e
find_external_traffic "$work/watched.pids"
status=$?
set -e
if [ "$status" -eq 0 ]; then
  echo "Observed external network traffic from the app or its WebKit helpers." >&2
  exit 1
elif [ "$status" -ne 1 ]; then
  echo "External network traffic check failed with exit code $status." >&2
  exit "$status"
fi

echo "No external network traffic observed from the app or its WebKit helpers (watched $watched_count PIDs across $sample_count samples)."
