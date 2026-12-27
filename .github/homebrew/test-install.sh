#!/bin/bash
# Run only on a fresh Mac build runner. Stage the pending release in Homebrew's cache.
set -euo pipefail
export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1
tap=$(mktemp -d)
mkdir "$tap/Formula"
python3 -B .github/homebrew/update_formula.py --preview "$TAG" "$ASSET" > "$tap/Formula/springkit.rb"
git -C "$tap" init -q
git -C "$tap" add Formula/springkit.rb
git -C "$tap" -c user.name=CI -c user.email=ci@example.invalid commit -qm "Test release formula"
brew tap char-yb/springkit "file://$tap"
formula=char-yb/springkit/springkit
if brew command trust >/dev/null 2>&1; then
  brew trust --formula "$formula"
fi
cache=$(brew --cache "$formula")
[[ "$cache" == *"--${ASSET##*/}" ]]
mkdir -p "$(dirname "$cache")"
cp "$ASSET" "$cache"
brew install "$formula"
test "$(springkit --version)" = "springkit ${TAG#v}"
brew test "$formula"
