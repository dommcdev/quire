# Quire's tests on the gate's test machine, with Word's fonts and then with GitHub's. `bash -s FOLDER`, code in FOLDER/src.
cd "$HOME/$1/src" 2>/dev/null || cd "$1/src" || exit 9
G=$(dirname "$PWD")
export RUSTUP_HOME=$G/rustup CARGO_HOME=$G/cargo CARGO_TARGET_DIR=$G/target PATH=$G/cargo/bin:$PATH CARGO_TERM_COLOR=never
kb=$(du -sk "$CARGO_TARGET_DIR/debug" 2>/dev/null | cut -f1)
[ "${kb:-0}" -gt 20000000 ] && rm -rf "$CARGO_TARGET_DIR/debug"
# Word's own font files (reference-fonts/), without the older editions that Linux packages: the same as reference.conf.
[ -e "$G/reference-fonts/windows/arial.ttf" ] || { echo "Word's fonts are missing here"; exit 9; }
sed "s#</fontconfig>#<dir>$G/reference-fonts</dir><selectfont><rejectfont>$(cd "$G/fonts/usr/share/fonts/TTF" 2>/dev/null && for f in [A-Z]*.TTF cour*.ttf treb*.ttf Trebuc*.ttf; do [ -e "$f" ] && printf '<glob>%s</glob>' "$PWD/$f"; done)</rejectfont></selectfont></fontconfig>#" "$G/here.conf" >"$G/reference.conf"
N="nice -n 15 ionice -c3 cargo test -q --no-fail-fast"
echo "== real"
FONTCONFIG_FILE=$G/reference.conf $N --workspace 2>&1
echo "== substitutes"
FONTCONFIG_FILE=$G/ci.conf $N -p quire-model -p quire-layout -p quire-formats 2>&1
echo "GATE TESTS DONE"
