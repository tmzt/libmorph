#!/usr/bin/env bash
# Build, bundle, sign and optionally open a libmorph app as a macOS .app:
# the desktop counterpart of examples/android/build.sh (plan
# docs/design/20261205_02_DESKTOP_KEYCHAIN_PLAN.md, decision 6).
#
#   scripts/macos.sh [--open] [--release] [-- <extra cargo args>]
#
# Three stages: cargo builds the binary (its build.rs describes the bundle
# with libmorph_build::macos_app), libmorph-bundle makes
# target/<profile>/<Name>.app, and codesign signs it with
# $LIBMORPH_SIGN_IDENTITY, ad hoc (-) when unset. An ad hoc signature
# changes with every build, so the login Keychain asks again after each
# rebuild until there is a signing identity. With --open, the app is
# opened as Finder would, with its log in target/<profile>/<binary>.log.
#
# Here it builds the securestore example (examples/macos/securestore). An
# app copies this script and sets PACKAGE and BINARY below; it gets
# libmorph-bundle with
#   cargo install --git https://github.com/tmzt/libmorph --tag libmorph-build-v<version> libmorph-build
# and points LIBMORPH_BUNDLE at it (by default the script builds the one in
# this workspace).
#
# cargo runs from the current directory, so a .cargo/config.toml above it
# (such as a local patch of libdevice or libmobile) applies.
set -euo pipefail

PACKAGE=libmorph-example-securestore-macos
BINARY=securestore

OPEN=0
PROFILE=debug
CARGO_PROFILE=()
CARGO_EXTRA=()
while [[ $# -gt 0 ]]; do
    case "$1" in
        --open) OPEN=1; shift ;;
        --release) PROFILE=release; CARGO_PROFILE=(--release); shift ;;
        --) shift; CARGO_EXTRA=("$@"); break ;;
        *) echo "unknown argument: $1" >&2; exit 2 ;;
    esac
done

[[ "$(uname -s)" == Darwin ]] || { echo "error: macOS only" >&2; exit 1; }

WORKSPACE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MANIFEST="$WORKSPACE/Cargo.toml"

# The target directory cargo uses (CARGO_TARGET_DIR and config included),
# and the triple when the extra cargo args name one.
TARGET_DIR="$(cargo metadata --manifest-path "$MANIFEST" --format-version 1 --no-deps \
    | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')"
[[ -n "$TARGET_DIR" ]] || { echo "error: no target directory from cargo metadata" >&2; exit 1; }
PROFILE_DIR="$TARGET_DIR/$PROFILE"
for ((i = 0; i < ${#CARGO_EXTRA[@]}; i++)); do
    case "${CARGO_EXTRA[$i]}" in
        --target) PROFILE_DIR="$TARGET_DIR/${CARGO_EXTRA[$((i + 1))]:-}/$PROFILE" ;;
        --target=*) PROFILE_DIR="$TARGET_DIR/${CARGO_EXTRA[$i]#--target=}/$PROFILE" ;;
    esac
done

echo "==> cargo build -p $PACKAGE ($PROFILE)"
cargo build --manifest-path "$MANIFEST" -p "$PACKAGE" --bin "$BINARY" \
    ${CARGO_PROFILE[@]+"${CARGO_PROFILE[@]}"} ${CARGO_EXTRA[@]+"${CARGO_EXTRA[@]}"}

BUNDLER="${LIBMORPH_BUNDLE:-}"
if [[ -z "$BUNDLER" ]]; then
    # The host's own build of libmorph-bundle, from this workspace.
    cargo build --manifest-path "$MANIFEST" -p libmorph-build --bin libmorph-bundle --quiet
    BUNDLER="$TARGET_DIR/debug/libmorph-bundle"
fi

echo "==> libmorph-bundle $PROFILE_DIR $BINARY"
APP="$("$BUNDLER" "$PROFILE_DIR" "$BINARY")"

IDENTITY="${LIBMORPH_SIGN_IDENTITY:--}"
if [[ "$IDENTITY" == - ]]; then KIND="ad hoc"; else KIND="identity"; fi
echo "==> codesign --sign '$IDENTITY' ($KIND)"
codesign --force --sign "$IDENTITY" "$APP"
codesign --verify --strict "$APP"
echo "==> $APP"

if [[ "$OPEN" == 1 ]]; then
    LOG="$PROFILE_DIR/$BINARY.log"
    : > "$LOG"
    open --stdout "$LOG" --stderr "$LOG" "$APP"
    echo "==> opened; log: tail -f '$LOG'"
fi
