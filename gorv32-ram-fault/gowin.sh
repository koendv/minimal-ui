# The Gowin EDA, sourced by ip/gen.sh and designs/build.sh.
# GOWIN: its install directory.
GOWIN=${GOWIN:-/opt/Gowin_V1.9.12.04}
# On Ubuntu the tools may need the system's freetype.
FREETYPE=${FREETYPE-/usr/lib/x86_64-linux-gnu/libfreetype.so.6}
[ -e "$FREETYPE" ] || FREETYPE=
gowin() { # tool arguments
  tool=$1; shift
  env LD_LIBRARY_PATH="$GOWIN/IDE/lib" LD_PRELOAD="$FREETYPE" \
    "$GOWIN/IDE/bin/$tool" "$@"
}
