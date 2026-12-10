#!/bin/sh
# Install the sourcecraft command, its skills and the public facts from the latest release
# (or SOURCECRAFT_VERSION=v0.0.13).
#   curl -fsSL https://raw.githubusercontent.com/hardcraft-ai/sourcecraft/main/install.sh | sh
# The command goes to ~/.local/bin (or SOURCECRAFT_BIN), the skills and the facts to
# ~/.local/share/sourcecraft; the skills are linked into ~/.claude/skills and the facts to where
# SourceCraft looks for them (~/SourceCraft/facts) when nothing is there yet. Running it again
# updates all of them. Catalogues, settings and a database are never touched.
set -eu
repo=hardcraft-ai/sourcecraft
ver="${SOURCECRAFT_VERSION:-latest}"
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) asset=sourcecraft-macos-arm64.tar.gz ;;
  Linux-x86_64) asset=sourcecraft-linux-x86_64.tar.gz ;;
  *) echo "no ready-made sourcecraft for $(uname -s) $(uname -m): build it from the source (README, 'From source')"; exit 1 ;;
esac
if [ -n "${SOURCECRAFT_BASE:-}" ]; then base="$SOURCECRAFT_BASE"; elif [ "$ver" = latest ]; then base="https://github.com/$repo/releases/latest/download"; else base="https://github.com/$repo/releases/download/$ver"; fi
bin="${SOURCECRAFT_BIN:-$HOME/.local/bin}"
share="$HOME/.local/share/sourcecraft"
home="${SOURCECRAFT_HOME:-$HOME/SourceCraft}"
mkdir -p "$bin" "$share" "$HOME/.claude/skills"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -fsSL "$base/$asset" -o "$tmp/cmd.tar.gz"
curl -fsSL "$base/sourcecraft-skills.tar.gz" -o "$tmp/skills.tar.gz"
tar -xzf "$tmp/cmd.tar.gz" -C "$tmp"
install -m 755 "$tmp/sourcecraft" "$bin/sourcecraft"
rm -rf "$share/skill" "$share/facts"
tar -xzf "$tmp/skills.tar.gz" -C "$share"
for s in "$share"/skill/*; do
  name="$(basename "$s")"
  dest="$HOME/.claude/skills/$name"
  if [ -e "$dest" ] && [ ! -L "$dest" ]; then echo "  left as it is: $dest is not a link made by this installer"; continue; fi
  ln -sfn "$s" "$dest"
done
echo "installed: $("$bin/sourcecraft" version)"
echo "  command  $bin/sourcecraft"
echo "  skills   $share/skill (linked into ~/.claude/skills)"
# The public facts: linked to where SourceCraft reads them, unless the user keeps facts of their own there.
facts="$home/facts"
if [ -n "${SOURCECRAFT_FACTS:-}" ]; then
  echo "  facts    $share/facts; SOURCECRAFT_FACTS names $SOURCECRAFT_FACTS, which is left as it is"
elif [ -L "$facts" ] && [ "$(readlink "$facts")" = "$share/facts" ]; then
  echo "  facts    $share/facts (linked at $facts)"
elif [ -e "$facts" ] || [ -L "$facts" ]; then
  echo "  facts    $share/facts; $facts is your own and is left as it is"
else
  mkdir -p "$home"
  ln -s "$share/facts" "$facts"
  echo "  facts    $share/facts (linked at $facts)"
fi
# With a database as the store the facts are rows of it: the new ones are taken in by a command.
if [ -n "${SOURCECRAFT_DB:-}" ] && [ "${SOURCECRAFT_DB:-}" != files ] || grep -q '"db"[[:space:]]*:' "$home/settings.json" 2>/dev/null; then
  echo "  note     a database is the store: 'sourcecraft db init' after an upgrade, then"
  echo "           'sourcecraft db import --from $share' takes in the facts it does not have yet"
fi
case ":$PATH:" in *":$bin:"*) ;; *) echo "  note     $bin is not on PATH: add it, or set SOURCECRAFT_BIN to a folder that is" ;; esac
command -v curl >/dev/null || echo "  note     curl is needed: the sellers are asked with it"
command -v git >/dev/null || echo "  note     git is needed for a catalogue kept in files: every change is a commit"
