#!/bin/sh
# whackagent — Xcode build phase "Architecture": a red architecture test fails the build.
# Run: /bin/sh Architecture/build-phase.sh → swift test on this package.
# Each issue → `<file>:<line>:<col>: error: <rule>`: Xcode shows it on the offending line.
# Owned by whackagent: /wa-update recopies it. Never edit it here.

cd "$(dirname "$0")/.." || exit 1
out=Architecture/.build/archtest
mkdir -p "$out" && rm -f "$out/events.jsonl"

# Clean macOS env: xcodebuild's iOS settings (SDKROOT, PLATFORM_NAME…) break swift test.
clean() {
  env -i HOME="$HOME" USER="$USER" TMPDIR="${TMPDIR:-/tmp}" PATH=/usr/bin:/bin:/usr/sbin:/sbin \
    ${DEVELOPER_DIR:+DEVELOPER_DIR="$DEVELOPER_DIR"} "$@"
}

clean swift test --package-path Architecture \
  --event-stream-output-path "$out/events.jsonl" --event-stream-version 0 > "$out/log.txt" 2>&1 && exit 0

# Xcode's phase PATH skips Homebrew: look where jq installs.
jq=
for bin in /usr/bin/jq /opt/homebrew/bin/jq /usr/local/bin/jq; do
  [ -x "$bin" ] && jq=$bin && break
done

if [ -s "$out/events.jsonl" ] && [ -z "$jq" ]; then
  echo "warning: jq not found: no error per offending line. Install it (macOS 15+ ships it, else brew install jq)."
elif [ -s "$out/events.jsonl" ]; then
  # Harmonize records each violation, then a summary on the test line: the summary is dropped.
  "$jq" -r '
    select(.kind == "event" and .payload.kind == "issueRecorded" and (.payload.issue.isKnown | not))
    | .payload
    | ([.messages[].text] | join("\n")) as $text
    | select($text | test("issues were found:") | not)
    | ($text | split("\n") | map(select(test("^(RULE|HOW TO FIX): "))) | join(" ")) as $rule
    | ($text | split("\n") | map(select(. != "" and . != "Issue recorded")) | join(" ")) as $plain
    | .issue.sourceLocation as $at
    | "\($at._filePath):\($at.line):\($at.column): error: \(if $rule == "" then $plain else $rule end)"
  ' "$out/events.jsonl"
fi
grep -E '(^|: )error: ' "$out/log.txt" | head -20
echo "error: architecture tests failed. Full log: $PWD/$out/log.txt"
exit 1
