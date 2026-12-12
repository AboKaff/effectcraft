#!/usr/bin/env bash
# Ease Lab's keyboard-shortcut scripts: ScriptUI panels take no keys in EffectCraft, but the
# scripts of File ▸ Scripts do (Edit ▸ Keyboard Shortcuts). Each script is the panel's own file
# with one line in front naming its action, so the panel stays the only copy of the code.
#
#   personal/make-shortcut-scripts.sh <out-dir>   → <out-dir>/Ease Lab/{Apply,Mirror,Null Chain}.jsx
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
panel="$here/scriptui-panels/Ease Lab.jsx"
out="${1:?usage: make-shortcut-scripts.sh <out-dir>}/Ease Lab"
mkdir -p "$out"
make() {
  { printf '// Ease Lab ▸ %s, for a keyboard shortcut (built from Ease Lab.jsx; edit that file).\n' "$1"
    printf 'var __easeLabAction = "%s";\n' "$2"
    cat "$panel"; } > "$out/$1.jsx"
}
make "Apply" apply
make "Mirror" mirror
make "Null Chain" nullChain
