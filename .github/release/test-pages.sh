#!/bin/sh
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export HOME="$tmp" PATH="$tmp:/usr/bin:/bin"
cat > "$tmp/curl" <<'MOCK'
#!/bin/sh
set -eu
while [ "$1" != "-o" ]; do shift; done
test "$3" = https://github.com/char-yb/springkit/releases/latest/download/install.sh
printf 'echo "%s" > "$HOME/result"\n' "$RELEASE" > "$2"
exit "${STATUS:-0}"
MOCK
chmod +x "$tmp/curl"
for tag in v0.1.5 v0.1.6; do
    RELEASE="$tag" sh < pages/index.html
    test "$(cat "$tmp/result")" = "$tag"
done
if STATUS=22 RELEASE=partial sh < pages/index.html; then exit 1; fi
test "$(cat "$tmp/result")" = v0.1.6
