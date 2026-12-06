#!/usr/bin/env bash
# Build, bundle, sign and optionally open a libmorph app as a macOS .app:
# the desktop counterpart of examples/android/build.sh (plan
# docs/design/20261205_02_DESKTOP_KEYCHAIN_PLAN.md, decision 6).
#
#   scripts/macos.sh [--open] [--release] [--self-signed <name>
#       [--regenerate-signing-key]] [-- <extra cargo args>]
#
# Three stages: cargo builds the binary (its build.rs describes the bundle
# with libmorph_build::macos_app), libmorph-bundle makes
# target/<profile>/<Name>.app, and codesign signs it. With --open, the app
# is opened as Finder would, with its log in target/<profile>/<binary>.log.
#
# Signing (the plan's 15:05 and 17:39 EST amendments). The identity is the
# first given of:
#   --self-signed <name>  a self-signed code-signing identity, made in the
#                         login Keychain first if there is none of that
#                         name (macOS asks for the login password once, to
#                         trust it for code signing);
#   $LIBMORPH_SIGN_IDENTITY;
#   SIGN_IDENTITY below, which an app sets to its own name.
# `-` is ad hoc. A missing SIGN_IDENTITY falls back to ad hoc with a
# warning: an ad hoc signature changes with every build, so the login
# Keychain asks again for each item after each rebuild. A stable identity
# asks once per item. --regenerate-signing-key (with --self-signed)
# deletes the identity and makes it again; items allowed under the old
# one ask once more each.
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
SIGN_IDENTITY="libmorph development"

OPEN=0
PROFILE=debug
CARGO_PROFILE=()
CARGO_EXTRA=()
SELF_SIGNED=""
REGENERATE=0
while [[ $# -gt 0 ]]; do
    case "$1" in
        --open) OPEN=1; shift ;;
        --release) PROFILE=release; CARGO_PROFILE=(--release); shift ;;
        --self-signed)
            [[ -n "${2:-}" ]] || { echo "error: --self-signed needs a name" >&2; exit 2; }
            SELF_SIGNED="$2"; shift 2 ;;
        --regenerate-signing-key) REGENERATE=1; shift ;;
        --) shift; CARGO_EXTRA=("$@"); break ;;
        *) echo "unknown argument: $1" >&2; exit 2 ;;
    esac
done
if [[ "$REGENERATE" == 1 && -z "$SELF_SIGNED" ]]; then
    echo "error: --regenerate-signing-key needs --self-signed <name>" >&2
    exit 2
fi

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

# Whether a valid code-signing identity named $1 is in the Keychain.
has_identity() {
    security find-identity -v -p codesigning | grep -qF "\"$1\""
}

# Make the self-signed code-signing identity $1 in the login Keychain: RSA
# 2048, ten years, codeSigning, usable by codesign, trusted for code
# signing only.
make_identity() {
    local name="$1" dir
    dir="$(mktemp -d)"
    # shellcheck disable=SC2064
    trap "rm -rf '$dir'" RETURN
    cat > "$dir/cert.cnf" <<EOF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $name
[ext]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
EOF
    /usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
        -config "$dir/cert.cnf" -keyout "$dir/key.pem" -out "$dir/cert.pem" 2>/dev/null
    /usr/bin/openssl pkcs12 -export -inkey "$dir/key.pem" -in "$dir/cert.pem" \
        -name "$name" -passout pass:libmorph -out "$dir/identity.p12"
    security import "$dir/identity.p12" -k "$HOME/Library/Keychains/login.keychain-db" \
        -P libmorph -T /usr/bin/codesign >/dev/null
    # Since macOS 10.12 a key's partition list must name Apple's tools too,
    # or codesign fails with errSecInternalComponent where no dialog can
    # be shown. security asks for the login password here, in the terminal.
    echo "==> letting codesign use the key (security asks for the login password)"
    security set-key-partition-list -S apple-tool:,apple:,codesign: -s \
        -l "$name" "$HOME/Library/Keychains/login.keychain-db" >/dev/null
    echo "==> trusting '$name' for code signing (macOS asks for the login password)"
    security add-trusted-cert -p codeSign -k "$HOME/Library/Keychains/login.keychain-db" \
        "$dir/cert.pem"
}

if [[ -n "$SELF_SIGNED" ]]; then
    IDENTITY="$SELF_SIGNED"
    if [[ "$REGENERATE" == 1 ]]; then
        echo "==> deleting the signing identity '$IDENTITY'"
        while security delete-identity -c "$IDENTITY" >/dev/null 2>&1; do :; done
    fi
    if has_identity "$IDENTITY"; then
        echo "==> signing identity '$IDENTITY' found"
    else
        echo "==> making the self-signed signing identity '$IDENTITY'"
        make_identity "$IDENTITY"
        has_identity "$IDENTITY" || {
            echo "error: '$IDENTITY' is still not a valid code-signing identity" >&2
            exit 1
        }
    fi
elif [[ -n "${LIBMORPH_SIGN_IDENTITY:-}" ]]; then
    IDENTITY="$LIBMORPH_SIGN_IDENTITY"
    if [[ "$IDENTITY" != - ]] && ! has_identity "$IDENTITY"; then
        echo "error: no code-signing identity '$IDENTITY'; make it with" >&2
        echo "  scripts/macos.sh --self-signed \"$IDENTITY\"" >&2
        exit 1
    fi
elif has_identity "$SIGN_IDENTITY"; then
    IDENTITY="$SIGN_IDENTITY"
else
    IDENTITY=-
    echo "warning: no signing identity '$SIGN_IDENTITY': signing ad hoc, so the" >&2
    echo "  login Keychain asks again after each rebuild; make it with" >&2
    echo "  scripts/macos.sh --self-signed \"$SIGN_IDENTITY\"" >&2
fi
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
