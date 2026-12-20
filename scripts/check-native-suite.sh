#!/usr/bin/env bash
set -euo pipefail
base="$(cd "$(dirname "$0")/.." && pwd)"
notes="${1:-$base/../DadoNotes}"
database="${2:-$base/../DadoDatabase}"
for file in native/ui/theme.slint native/ui/suite.slint native/src/suite_native.rs; do
  cmp "$base/$file" "$notes/$file"
  cmp "$base/$file" "$database/$file"
done
printf 'Shared Dado native UI and updater are identical.\n'
