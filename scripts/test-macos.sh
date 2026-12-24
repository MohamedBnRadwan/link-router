#!/bin/bash
# Tries LinkRouter.app on a real Mac: that macOS hands it links, that rules
# work, and that its windows appear. For a throwaway Mac such as a GitHub
# runner, because it replaces LinkRouter's saved rules and history.
#
# Usage: scripts/test-macos.sh <path to LinkRouter.app> <screenshot folder>
set -euo pipefail

app=/Applications/LinkRouter.app
shots=$2
data="$HOME/Library/Application Support/LinkRouter"
history="$data/history.jsonl"
launch_services=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support

mkdir -p "$shots" "$data"
rm -rf "$app" "$history"
cp -R "$1" "$app"
"$launch_services/lsregister" -f "$app"
cat > "$data/rules.json" <<'JSON'
{
  "sites": { "example.com": "safari" },
  "pages": {},
  "links": {},
  "blocked_sites": ["example.org"],
  "blocked_apps": {}
}
JSON

fail() {
  echo "FAILED: $1"
  echo "--- History:"
  cat "$history" 2>/dev/null || echo "(empty)"
  echo "--- LinkRouter processes:"
  pgrep -lx linkrouter || echo "(none)"
  echo "--- Crash reports:"
  head -c 6000 "$HOME/Library/Logs/DiagnosticReports/"linkrouter*.ips 2>/dev/null || echo "(none)"
  screencapture -x "$shots/failed.png" || true
  exit 1
}

# Tries a command for up to 30 seconds.
wait_for() {
  for _ in $(seq 60); do
    if "$@" > /dev/null 2>&1; then return 0; fi
    sleep 0.5
  done
  return 1
}

# Waits up to 3 minutes for LinkRouter's window: the first one is slow on a Mac
# that has never shown a web view. Says how long it took.
wait_for_window() {
  local start=$SECONDS
  for _ in 1 2 3 4 5 6; do
    if wait_for window_shown; then
      echo "Shown after $((SECONDS - start)) seconds"
      return 0
    fi
    if stopped; then return 1; fi
  done
  return 1
}

# Whether the history has a line with this link and this text.
logged() { grep -F "\"url\":\"$1\"" "$history" | grep -qF "$2"; }

stopped() { ! pgrep -x linkrouter; }

# Whether LinkRouter shows a window, not counting small helper windows.
window_shown() { "$shots/windows" LinkRouter; }

# Whether that window is clear of the menu bar and the Dock.
window_fits() { "$shots/windows" LinkRouter fits; }

cat > "$shots/windows.swift" <<'SWIFT'
import AppKit

let screen = NSScreen.screens[0]
let top = screen.frame.maxY - screen.visibleFrame.maxY
let bottom = screen.frame.maxY - screen.visibleFrame.minY
let mustFit = CommandLine.arguments.count > 2

let windows = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as? [[String: Any]] ?? []
let shown = windows.contains { window in
    let bounds = window[kCGWindowBounds as String] as? [String: Double] ?? [:]
    let y = bounds["Y", default: 0], height = bounds["Height", default: 0]
    return window[kCGWindowOwnerName as String] as? String == CommandLine.arguments[1]
        && height > 200
        && (!mustFit || (y >= top && y + height <= bottom))
}
exit(shown ? 0 : 1)
SWIFT
swiftc -o "$shots/windows" "$shots/windows.swift"

echo "A link to a blocked site"
open -a "$app" https://example.org/blocked
wait_for logged https://example.org/blocked '"blocked"' || fail "the blocked link is not in the history"
wait_for stopped || fail "LinkRouter still runs after a blocked link"

echo "Several links at once"
open -a "$app" https://example.org/1 https://example.org/2 https://example.org/3
for n in 1 2 3; do
  wait_for logged "https://example.org/$n" '"blocked"' || fail "link $n of 3 was lost"
done
wait_for stopped || fail "LinkRouter still runs after several links"

echo "A link with a rule for Safari"
open -a "$app" https://example.com/rule
wait_for logged https://example.com/rule '"browser_id":"safari"' || fail "the rule did not open Safari"
wait_for stopped || fail "LinkRouter still runs after a rule"

echo "The picker"
open -a "$app" https://example.net/pick
wait_for_window || fail "the picker did not appear"
wait_for window_fits || fail "the picker is partly behind the Dock"
sleep 2
screencapture -x "$shots/picker.png"
pkill -x linkrouter
wait_for stopped || fail "the picker did not close"

echo "The setup screen"
open -a "$app"
wait_for_window || fail "the setup screen did not appear"
wait_for window_fits || fail "the setup screen is partly behind the Dock"
sleep 2
screencapture -x "$shots/setup.png"
pkill -x linkrouter

rm "$shots/windows" "$shots/windows.swift"
echo "--- History:"
cat "$history"
echo "Everything worked."
