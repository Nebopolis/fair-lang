#!/usr/bin/env bash
# check-design.sh PART: checks one part of the design, and fails on a finding that
# known-design-failures.tsv does not list. Each row there is a code, the first
# element the finding names, and the ticket that settles it.
set -uo pipefail

here=$(cd "$(dirname "$0")" && pwd)
out=$(mktemp)
err=$(mktemp)
trap 'rm -f "$out" "$err"' EXIT

./target/debug/fair check design --json --probes --part "$1" > "$out" 2> "$err"
code=$?
cat "$err"
grep '^\[probe\]' "$out"
if [ "$code" -gt 1 ]; then
  echo "the check itself failed with exit code $code"
  exit "$code"
fi
if grep -q '^\[probe\] failed\|^nothing is compared' "$err"; then
  exit 1
fi

grep -v '^\[probe\]' "$out" | jq -r --rawfile known "$here/known-design-failures.tsv" '
  ($known | split("\n") | map(select(length > 0 and (startswith("#") | not)) | split("\t"))) as $rows
  | [.findings[] | select(.severity != "note")
      | .code as $code
      | (.message | [scan("[A-Za-z0-9_]+(?:\\.[A-Za-z0-9_]+)+")][0] // "") as $of
      | . + {of: $of, ticket: ([$rows[] | select(.[0] == $code and .[1] == $of)][0][2])}]
  | (map(select(.ticket)) | .[] | "known, \(.ticket): \(.code) \(.at) \(.of)"),
    (map(select(.ticket | not)) | .[] | "NEW: \(.severity)[\(.code)] \(.at): \(.message)"),
    "\(map(select(.ticket)) | length) known, \(map(select(.ticket | not)) | length) new"
  ' | tee "$err"
[ "${PIPESTATUS[1]}" -eq 0 ] && grep -q ' known, 0 new$' "$err"
