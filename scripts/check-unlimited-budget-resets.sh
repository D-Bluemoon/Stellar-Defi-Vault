#!/usr/bin/env bash
set -euo pipefail

violations=0
while IFS=: read -r file line _; do
  previous_line=$((line - 1))
  reason=$(sed -n "${previous_line}p" "$file")
  if [[ ! "$reason" =~ ^[[:space:]]*//[[:space:]]*budget-ok:[[:space:]]*[^[:space:]].*$ ]]; then
    echo "::error file=${file},line=${line}::reset_unlimited() requires an adjacent // budget-ok: <reason> comment"
    violations=$((violations + 1))
  fi
done < <(grep -nHE '\.budget\(\)\.reset_unlimited\(\)' src tests --include='*.rs' || true)

if (( violations > 0 )); then
  exit 1
fi

echo "All unlimited-budget resets have an adjacent justification."
