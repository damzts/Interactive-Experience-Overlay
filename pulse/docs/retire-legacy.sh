#!/usr/bin/env bash
# Removes the old Node/React project, which is everything tracked outside KEEP.
#   bash pulse/docs/retire-legacy.sh           lists what would go, changes nothing
#   bash pulse/docs/retire-legacy.sh --apply   stages the removal, commits nothing
# Files git does not track stay on disk. The old code stays readable at the tag it creates.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

TAG=legacy-final
KEEP='^(pulse/|\.github/workflows/pulse\.yml$|\.gitignore$|README\.md$)'

mapfile -t gone < <(git ls-files | grep -vE "$KEEP" || true)
[ ${#gone[@]} -gt 0 ] || { echo "nothing to remove"; exit 0; }

printf '%s\n' "${gone[@]}" | awk -F/ '{ n[NF > 2 ? $1 "/" $2 : $1]++ } END { for (k in n) print n[k], k }' | sort -k2
echo "${#gone[@]} files"

# Only prose may still mention the old project. Code that does would break.
if git grep -nE '@ieom|packages/|\.\./(assets|scripts)/' -- pulse ':!pulse/*.md' ':!pulse/docs'; then
  echo "pulse still uses the old project, see above" >&2
  exit 1
fi

[ "${1:-}" = --apply ] || { echo "dry run: pass --apply to stage this"; exit 0; }
git diff --quiet HEAD -- . ":!pulse" || { echo "commit or stash your changes to these files first" >&2; exit 1; }

git rev-parse -q --verify "refs/tags/$TAG" >/dev/null || git tag -a "$TAG" -m "The Node/React overlay, before Pulse replaced it"
printf '%s\n' "${gone[@]}" | git rm -q --pathspec-from-file=-

# The old rules hid every .jpg, so a new persona picture would have been left out silently.
printf '%s\n' '.env' '.claude/' >.gitignore
cat >README.md <<EOF
# Interactive Experience Overlay

Pulse, a stream overlay with a persona. Start with [pulse/README.md](pulse/README.md).

The Node/React project that came before it is at the tag \`$TAG\`.
EOF
git add .gitignore README.md
echo "staged. Run the checks in pulse/, then commit."
