#!/bin/sh
set -eu
PREFIX=${PREFIX:-"$HOME/.local"}
DESTDIR=${DESTDIR:-}
RELEASE_URL="https://github.com/Ruraam/Zyq/releases/latest/download"
case "$PREFIX" in /*) ;; *) echo "install.sh: PREFIX doit être absolu." >&2; exit 2 ;; esac
if [ -z "${HOME:-}" ]; then echo "install.sh: HOME doit être défini." >&2; exit 2; fi
ARCH=$(uname -m)
case "$ARCH" in
  aarch64|arm64)
    if command -v ldd >/dev/null 2>&1 && ldd --version 2>&1 | grep -qi musl; then
      SUFFIX="aarch64-unknown-linux-musl"
    elif [ -e /lib/ld-musl-aarch64.so.1 ] || [ -e /usr/lib/ld-musl-aarch64.so.1 ]; then
      SUFFIX="aarch64-unknown-linux-musl"
    else SUFFIX="aarch64-unknown-linux-gnu"; fi ;;
  x86_64|amd64) SUFFIX="x86_64-unknown-linux-musl" ;;
  *) echo "ZYQ: architecture Linux non prise en charge: $ARCH" >&2; exit 1 ;;
esac
CACHE_HOME=${XDG_CACHE_HOME:-"$HOME/.cache"}
mkdir -p "$CACHE_HOME"
WORK=$(mktemp -d "$CACHE_HOME/zyq-install.XXXXXX")
trap 'rm -rf "$WORK"' EXIT HUP INT TERM
fetch() {
  url=$1; output=$2
  if command -v curl >/dev/null 2>&1; then curl -fL --retry 2 --connect-timeout 15 "$url" -o "$output"
  elif command -v wget >/dev/null 2>&1; then wget -O "$output" "$url"
  else echo "ZYQ: curl ou wget est nécessaire." >&2; exit 1; fi
}
echo "==> Recherche du binaire ZYQ pour $ARCH ($SUFFIX)"
fetch "$RELEASE_URL/SHA256SUMS" "$WORK/SHA256SUMS"
set -- $(awk -v suffix="$SUFFIX" '$2 ~ ("^zyq-v.*-" suffix "$") { print $2 }' "$WORK/SHA256SUMS")
if [ "$#" -ne 1 ]; then echo "ZYQ: aucun binaire unique trouvé pour $SUFFIX." >&2; exit 1; fi
ASSET=$1
echo "==> Téléchargement de $ASSET"
fetch "$RELEASE_URL/$ASSET" "$WORK/$ASSET"
EXPECTED=$(awk -v name="$ASSET" '$2 == name { print $1 }' "$WORK/SHA256SUMS")
if [ -z "$EXPECTED" ]; then echo "ZYQ: checksum absent pour $ASSET." >&2; exit 1; fi
if command -v sha256sum >/dev/null 2>&1; then
  printf '%s  %s\n' "$EXPECTED" "$WORK/$ASSET" | sha256sum -c -
elif command -v shasum >/dev/null 2>&1; then
  printf '%s  %s\n' "$EXPECTED" "$WORK/$ASSET" | shasum -a 256 -c -
else echo "ZYQ: sha256sum ou shasum est nécessaire." >&2; exit 1; fi
BINDIR="$DESTDIR$PREFIX/bin"
echo "==> Installation dans $BINDIR/zyq"
install -d "$BINDIR"
install -m 0755 "$WORK/$ASSET" "$BINDIR/zyq"
"$BINDIR/zyq" -e '2+3*4' >/dev/null
if [ -z "$DESTDIR" ] && [ "$PREFIX" = "$HOME/.local" ]; then
  add_path_block() {
    file=$1
    if ! grep -Fq '# >>> zyq PATH >>>' "$file" 2>/dev/null; then
      cat >> "$file" <<'PATH_BLOCK'

# >>> zyq PATH >>>
case ":$PATH:" in
  *":$HOME/.local/bin:"*) ;;
  *) export PATH="$HOME/.local/bin:$PATH" ;;
esac
# <<< zyq PATH <<<
PATH_BLOCK
    fi
  }
  shell_name=${SHELL##*/}
  case "$shell_name" in
    bash) if [ -f "$HOME/.bash_profile" ]; then add_path_block "$HOME/.bash_profile"; else add_path_block "$HOME/.profile"; fi; add_path_block "$HOME/.bashrc" ;;
    zsh) add_path_block "$HOME/.zprofile"; add_path_block "$HOME/.zshrc" ;;
    fish)
      fish_dir="$HOME/.config/fish/conf.d"; mkdir -p "$fish_dir"; fish_file="$fish_dir/zyq-path.fish"
      if ! grep -Fq 'zyq PATH' "$fish_file" 2>/dev/null; then
        cat >> "$fish_file" <<'FISH_BLOCK'
# zyq PATH
fish_add_path --path "$HOME/.local/bin"
FISH_BLOCK
      fi ;;
    *) add_path_block "$HOME/.profile" ;;
  esac
fi
echo "ZYQ installé. Test: zyq -e '2+3*4' (résultat attendu: 14)."
if [ -z "$DESTDIR" ] && [ "$PREFIX" = "$HOME/.local" ]; then
  case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) echo 'Ouvrez un nouveau terminal, ou exécutez: export PATH="$HOME/.local/bin:$PATH"' ;; esac
fi
