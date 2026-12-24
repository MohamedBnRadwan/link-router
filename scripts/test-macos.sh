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

# Whether the history has a line with this link and this text.
logged() { grep -F "\"url\":\"$1\"" "$history" | grep -qF "$2"; }

stopped() { ! pgrep -x linkrouter; }

# Whether LinkRouter shows a window, not counting small helper windows.
window_shown() { "$shots/windows" LinkRouter; }

cat > "$shots/windows.swift" <<'SWIFT'
import CoreGraphics
import Foundation

let windows = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as? [[String: Any]] ?? []
let shown = windows.contains { window in
    let bounds = window[kCGWindowBounds as String] as? [String: Double] ?? [:]
    return window[kCGWindowOwnerName as String] as? String == CommandLine.arguments[1]
        && bounds["Height", default: 0] > 200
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
wait_for window_shown || fail "the picker did not appear"
sleep 2
screencapture -x "$shots/picker.png"
pkill -x linkrouter
wait_for stopped || fail "the picker did not close"

echo "The setup screen"
open -a "$app"
wait_for window_shown || fail "the setup screen did not appear"
sleep 2
screencapture -x "$shots/setup.png"
pkill -x linkrouter

rm "$shots/windows" "$shots/windows.swift"
echo "--- History:"
cat "$history"
echo "Everything worked."
