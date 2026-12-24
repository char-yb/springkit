#!/bin/sh
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export HOME="$tmp/home" SHELL=/bin/zsh PATH="$tmp/bin:/usr/bin:/bin"
mkdir -p "$HOME" "$tmp/bin"
cat > "$tmp/bin/curl" <<'MOCK'
#!/bin/sh
set -eu
while [ "$1" != "-o" ]; do shift; done
case "$3" in
  https://github.com/char-yb/springkit/releases/download/v0.1.5/springkit-*) ;;
  *) exit 1 ;;
esac
printf '%s' "${PAYLOAD-good}" > "$2"
MOCK
chmod +x "$tmp/bin/curl"
hash=$(printf good | shasum -a 256 | cut -d' ' -f1)
sed -e 's/@TAG@/v0.1.5/g' -e "s/@SHA_[A-Z0-9_]*@/$hash/g" install.sh.in > "$tmp/install"
bin="$HOME/.local/bin/springkit"
sh "$tmp/install"
test -x "$bin"
test "$(cat "$bin")" = good
sh "$tmp/install"
test "$(grep -c '.local/bin' "$HOME/.zshrc")" = 1
if PAYLOAD=bad sh "$tmp/install"; then exit 1; fi
test "$(cat "$bin")" = good
rm "$bin"
ln -s "$HOME/.zshrc" "$bin"
if sh "$tmp/install"; then exit 1; fi
test -L "$bin"
