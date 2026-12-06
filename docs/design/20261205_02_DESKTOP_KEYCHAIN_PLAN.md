---
title: libhardline's vault traits on libmorph's key store, and macOS app bundles through libmorph-build and a script
date: 2026-12-05
status: In implementation
covers:
  - "libmorph's key store and secure store as libhardline's `KeyVault` and
    `BlobStore`, so an app on the desktop (and on Android) needs no adapter
    of its own: `HardlineVault<K>` and `HardlineBlobStore`, with the key's
    kind chosen by the app"
  - "libhardline made public, since libmorph (public) depends on it"
  - "Checks that libmorph's traits and libhardline's copies stay the same:
    the name rules and limits, the flags, the errors one for one, and the
    same results through both for one key and one blob"
  - "Bundling a macOS desktop build as an .app with libmorph-build
    (`macos_app`), and building, bundling, signing and opening it with
    `scripts/macos.sh`, as Android goes through libmorph-build and
    `scripts/android.sh`; signed ad hoc until there is a signing identity"
  - "Not covered, for a later plan once there is an Apple signing
    identity: the data-protection Keychain, its access group, enforced
    unlock flags, and moving items from the login Keychain. Also not
    covered: notarization; the App Store sandbox; Windows and Linux"
sources:
  - "The owner, 2026-12-05: \"in addition add support to libmorph for using the keychain from a desktop app on Mac, using the copy from libhardline and the existing script/build infrastructure\"; to the open questions: \"b\" (libmorph implements libhardline's traits itself, behind a feature), \"the libmorph version is fine (we should be validating they are the same though, the traits should also be compatible in abi)\", \"yes\" to libmorph-build with a scripts/macos.sh, \"libmorph plans can be in its main\", \"Apple ID and signing comes later\"; on where the adapter lives, libhardline being private and libmorph public: \"no, it can be in libmorph and public\""
  - libhardline 0.1.0 at cf596d5: crates/libhardline-core/src/vault.rs (`NoiseKey`, `KeyVault`, `with_key`, `BlobStore`, `VaultError`, `check_name`, `MAX_NAME_LEN = 64`)
  - libdevice v0.1.4: src/key_store.rs (`SecretKey`, `FLAG_DEVICE_UNLOCK_REQUIRED`, `FLAG_APP_UNLOCK_REQUIRED`, `MAX_NAME_LEN = 64`), src/key_store/vault.rs and src/secure_store.rs (the login Keychain, flags not enforced)
  - flankr apps/companion/src/keys.rs at 5d9f7c5: `NoiseStatic` (`KIND = "flankr.noise.x25519.v1"`), `MorphVault`, `MorphBlobStore`, `VaultStaticKey` and the error maps, which this plan generalizes
  - flankr apps/companion/scripts/android.sh (the two-stage build `macos.sh` follows)
related:
  - docs/design/20261022_06_KEY_STORE_PLAN.md (the key store whose shape libhardline copies)
  - docs/design/20261205_01_DESKTOP_APPS_PLAN.md (the desktop window the bundle runs)
---

# libhardline's vault traits on libmorph, and macOS app bundles

## 1. Why

libhardline copies libmorph's key-store shape as its own traits
(`KeyVault`, `BlobStore`, `NoiseKey`), so that it need not depend on
libmorph. Each app then writes the same adapter between the two: flankr's
is `MorphVault` and `MorphBlobStore` in `apps/companion/src/keys.rs`.
This plan puts that adapter in libmorph, checks that the two shapes stay
the same, and makes a macOS desktop build into an app bundle, the form a
desktop app's keys will later need for the data-protection Keychain.

## 2. Decisions

1. **The adapter is in libmorph, behind a feature `hardline`, and
   libhardline is public.** libmorph is a public repository, and Cargo
   fetches an optional git dependency even with its feature off: tried
   on 2026-12-05, a crate with libhardline-core as an optional git
   dependency fails `cargo generate-lockfile` without GitHub credentials
   while libhardline is private. So libhardline is made public before
   the adapter's first commit (step 1), and libmorph then depends on
   `libhardline-core` by git rev, optional, enabled by `hardline`.
   Below it is called *the adapter*, in `libmorph::hardline`.
2. **The key's kind is the app's.** A key stored by libmorph carries a
   kind string, and an app's existing keys must keep reading. So:

   ```rust
   /// The kind an app stores its Noise keys under, e.g.
   /// "flankr.noise.x25519.v1".
   pub trait NoiseKind: Send + Sync + 'static {
       const KIND: &'static str;
   }

   /// libmorph's key store as libhardline's KeyVault: X25519 keys of
   /// kind K, generated with flags `flags`.
   pub struct HardlineVault<K: NoiseKind> { /* Vault, flags */ }
   impl<K: NoiseKind> HardlineVault<K> {
       pub fn new(vault: Vault) -> Self;           // flags 0
       pub fn with_flags(vault: Vault, flags: u8) -> Self;
       pub fn vault(&self) -> &Vault;
   }
   impl<K: NoiseKind> libhardline::KeyVault for HardlineVault<K> { … }

   /// libmorph's secure store as libhardline's BlobStore.
   pub struct HardlineBlobStore { /* SecureStore */ }
   impl HardlineBlobStore { pub fn new(store: SecureStore) -> Self; pub fn store(&self) -> &SecureStore; }
   impl libhardline::BlobStore for HardlineBlobStore { … }

   /// libmorph's errors as libhardline's, one for one where they share a
   /// variant, else Platform with the text.
   pub fn vault_error(e: KeyStoreError) -> VaultError;
   pub fn blob_error(e: SecureStoreError) -> VaultError;
   ```

   The key type is flankr's `NoiseStatic` made generic over `K`: a boxed
   `[u8; 32]`, zeroized on drop, sealed as its 32 bytes, so a key flankr
   0.8.x stored reads back unchanged with `K::KIND` set to
   `"flankr.noise.x25519.v1"`. `HardlineVault` also gives a
   `libhardline::StaticKey` for a name (as flankr's `VaultStaticKey`),
   whose Diffie-Hellman logs a key-store failure and returns `None`.
3. **The same libhardline.** The adapter depends on `libhardline-core` at
   one pinned rev and re-exports it as `hardline::core`, so an app names
   the exact traits the adapter implements. Two different revs would be
   two different traits and fail to compile; the re-export makes the
   right one easy to name.
4. **Checks that the copies stay the same.** Rust gives traits no stable
   binary ABI, so "the same" is checked as their shape, constants and
   behaviour, in tests under the feature that fail when either side
   drifts:
   - **constants**, as compile-time assertions: libdevice's
     `key_store::MAX_NAME_LEN`, `secure_store::MAX_NAME_LEN` and
     libhardline's `MAX_NAME_LEN` are equal (64);
   - **names**: libdevice's name check and libhardline's `check_name` agree
     on every name of up to 66 bytes over the alphabet
     `[A-Za-z0-9._-]` plus a space, `/` and a non-ASCII byte, sampled
     (all lengths 0 to 3 exhaustively, then 10,000 seeded random names);
   - **flags**: `with_flags` stores the byte given, a vault that does not
     enforce a flag answers `UnsupportedFlags(byte)` through both, and the
     unlock-required bits mean the same in both;
   - **errors**: each `KeyStoreError` and `SecureStoreError` variant maps
     to the `VaultError` variant of the same name and meaning, and a new
     variant on either side fails a test with an exhaustive match;
   - **behaviour**: one sequence (generate, public, `with_key` and a
     Diffie-Hellman against a fixed peer, delete, delete again; put, get,
     replace, delete) gives the same results through
     `HardlineVault`/`HardlineBlobStore` over libdevice's memory vault as
     through libhardline's `MemoryVault`;
   - **signatures**: one test type implements both libmorph's
     `SecretKey` and libhardline's `NoiseKey`, so a change in either
     trait's methods fails to compile.
5. **The bundle, in libmorph-build.** `libmorph_build::macos_app(id)`,
   the desktop counterpart of `gradle_project(id)`, configures a bundle
   from the app's build script: name, bundle id (`APP_ID`), version from
   the crate, minimum macOS, the URL schemes the app registers, and the
   icon from the same source as Android's. A build script runs before
   linking, so the bundling is done by `libmorph-build`'s binary,
   `libmorph-bundle <target dir> <binary>`, which writes
   `target/<profile>/<Name>.app` (`Contents/MacOS/<binary>`,
   `Contents/Info.plist`, `Contents/Resources/<icon>.icns`).
6. **The script.** `scripts/macos.sh [--open] [--release] [-- <cargo
   args>]` in an app's repository, modelled on `scripts/android.sh`:
   cargo builds the binary, `libmorph-bundle` makes the .app, and
   `codesign --force --sign "${LIBMORPH_SIGN_IDENTITY:--}"` signs it.
   Until the owner has a signing identity the default is ad hoc (`-`):
   the login Keychain still asks once after each rebuild, as now.
   libmorph ships the script as `scripts/macos.sh` for its examples; an
   app copies it, as flankr copied `android.sh`.

## 3. Steps

1. **The adapter.** Decisions 1 to 3, once libhardline is public.
   **Done when:** `cargo generate-lockfile` in a clean clone of libmorph
   succeeds without GitHub credentials, and a test generates, uses and
   deletes a key and a blob through `HardlineVault` and
   `HardlineBlobStore` over libdevice's memory vault.
2. **The checks.** Decision 4. **Done when:** every check passes, and
   changing `MAX_NAME_LEN` on one side, or adding an error variant,
   makes one fail (tried and reverted, and said so in the commit).
3. **The bundle.** Decision 5. **Done when:** the `securestore` example
   bundles into an .app whose Info.plist has its id, version and URL
   scheme, and which opens from Finder.
4. **The script.** Decision 6. **Done when:** `scripts/macos.sh --open`
   builds, bundles, signs ad hoc and opens the `securestore` example,
   which stores and reads a key in the login Keychain.
5. **flankr on the adapter** (a flankr change, in its own plan or
   amendment when this is released): `apps/companion` replaces
   `MorphVault`, `MorphBlobStore` and `VaultStaticKey` with the adapter
   and `struct FlankrNoise; impl NoiseKind for FlankrNoise { const KIND
   = "flankr.noise.x25519.v1"; }`. **Done when:** the S23 and the Mac
   reconnect with the keys they already have.

## Amendment — 2026-12-05 18:40 EST: keys through libkeychain, not a libhardline dependency

The owner, 2026-12-05: "both libmorph and libhardline need a version of
the keychain code, each should have it enabled by feature with an
adaptive trait (this handles the pure cli and mobile/desktop app cases),
we don't need to too active versions of the code running"; "the plan would
be more like a libkeychain used alongside the other crates which both
libdevice and libhardline depend on"; "yes, let's put it in flankrapp and
make it public (MIT/Apache-2 Rust-style license)"; "the Android
implementation stays in libmobile with the traits now coming from
libkeychain, the Mac implementation moves to libkeychain".

This replaces the front matter's first two `covers` items and its
"libhardline made public" item, decisions 1 to 4, and steps 1, 2 and 5.
The bundle (decision 5), the script (decision 6) and steps 3 and 4 stay.

1. **libkeychain** (`github.com/flankrapp/libkeychain`, public, MIT OR
   Apache-2.0) holds the vault traits, the key-store engine behind a
   `Backend` trait, the macOS Keychain stores and the `EngineVault`
   adapter, under its plan
   `~/src/libkeychain/docs/design/20261205_01_LIBKEYCHAIN_EXTRACTION_PLAN.md`.
   libdevice (the Mac side, through libkeychain), libmobile (Android's
   Keystore, implementing libkeychain's `Backend`) and libhardline (a
   `keychain` feature for command-line programs) all pin one rev of it,
   so one copy is built. libhardline stays private, and libmorph does not
   depend on it.
2. **libmorph's feature, `key-vault`** (replacing `hardline`), adds
   `ctx.key_vault::<K: NoiseKind>()`, an `EngineVault<K, Vault>` over the
   same `Vault` as `ctx.key_store()`, and `ctx.blob_store()`, a
   `BlobStore` over `ctx.secure_store()`. They are libkeychain's types,
   re-exported as `libmorph::key_vault`, over libdevice's `Vault` on the
   desktop and libmobile's on Android.
3. **No drift checks.** With one definition of the traits and one engine
   there is nothing to compare; decision 4 goes. What stays is a test,
   under `key-vault` with libdevice's memory vault, that a key made
   through `ctx.key_vault::<K>()` reads through `key_store::with_key` and
   the other way round.
4. **Steps.** Step 1 becomes "libmorph on libdevice 0.1.5 and libmobile
   0.5.6 (libkeychain plan, steps 6 and 7), with `key-vault`"; **Done
   when:** the test of item 3 passes, and `cargo generate-lockfile` in a
   clean clone of libmorph succeeds without GitHub credentials. Step 2
   (the drift checks) is dropped. Step 5 becomes flankr's app using
   `ctx.key_vault::<FlankrNoise>()` and `ctx.blob_store()` in place of
   `MorphVault` and `MorphBlobStore`; **Done when:** as before, the S23
   and the Mac reconnect with the keys they already have.

## Amendment — 2026-12-05 20:10 EST: approved by the owner

The owner approved this plan on 2026-12-05 ("approve the libmorph
keychain plan"), as amended at 18:40 EST. It stays `Draft` until its
first implementing commit, which sets `In implementation` and makes it
immutable. Nothing else in it changes. For its step 1, libdevice 0.1.5
and libmobile 0.5.6 are released, both on libkeychain 0.1.1 (tag
`v0.1.1`).

## Amendment — 2026-12-05 20:12 EST: implementation started, and this document is now immutable

The owner, 2026-12-05: "yes, start it in a subagent". Implementation
starts with step 1, on the branch `keychain`. From now on this document
changes only by amendments, on the owner's explicit instruction.

## Amendment — 2026-12-06 15:05 EST: a local signing identity, named by each app

The owner approved signing with a stable local identity instead of ad
hoc, and added on 2026-12-06: "allow naming the certificate so other
apps that use the build scripts can use their own". The cause, found
in step 4's run: decision 6 said the login Keychain asks "once after
each rebuild". In fact it asks once for each Keychain item the app
touches after each rebuild. Each item's access list names the program
that made it, and an ad hoc signature changes with every build. The
securestore example has three items, so it showed up to four dialogs
in one run.

A self-signed code-signing certificate gives a signature that stays
the same across rebuilds, so an item the app made, or that was allowed
once, never asks again. This amendment replaces decision 6's sentences
from "`codesign --force --sign "${LIBMORPH_SIGN_IDENTITY:--}"` signs it"
to "as now", and adds a step 6:

1. **Making the identity: `scripts/macos-identity.sh [<name>]`.** It
   makes a self-signed certificate named `<name>` in the login Keychain,
   with its private key; the default name is `libmorph development`.
   - **The certificate:** RSA 2048, valid for ten years, key usage
     `digitalSignature`, extended key usage `codeSigning`, made with
     `openssl` and imported with `security import … -T /usr/bin/codesign`.
   - **Trust:** `security add-trusted-cert -p codeSign` trusts it for
     code signing only. macOS asks for the login password once, here.
   - **Re-running:** when a valid code-signing identity of that name
     already exists (`security find-identity -v -p codesigning`), the
     script says so and changes nothing.
   - **Other apps:** an app copies this script as it copies `macos.sh`
     and runs it with its own name, such as `flankr development`.
2. **Signing with it: `scripts/macos.sh`.** Beside `PACKAGE` and
   `BINARY` the script gets `SIGN_IDENTITY="libmorph development"`, which
   an app that copies it sets to its own name. The identity used is the
   first given of:
   1. a new option, `--identity <name>`;
   2. `$LIBMORPH_SIGN_IDENTITY`;
   3. `SIGN_IDENTITY`.

   `-` still means ad hoc. A name given by `--identity` or the variable
   must be a valid code-signing identity; if it isn't, the script stops
   and names `scripts/macos-identity.sh "<name>"`. When `SIGN_IDENTITY`'s
   identity doesn't exist, the script signs ad hoc, warning that the
   Keychain will ask again after each rebuild and how to make the
   identity. The script prints the identity it signed with, and
   `codesign --verify --strict` checks the result as now.
3. **Items made under an ad hoc signature** still name that old
   signature, and ask once more each. Nothing removes them on its own:
   deleting them (for example
   `security delete-generic-password -s <service> -a <account>`) or
   choosing Always Allow once each moves them to the new identity.
4. **A new step 6, the signing identity.** Items 1 to 3. **Done when:**
   - `scripts/macos-identity.sh` makes `libmorph development` on the
     Mac mini, asking for the login password once, and a second run
     changes nothing;
   - with the securestore example's old items deleted,
     `scripts/macos.sh --open` stores and reads its key without a
     Keychain dialog, and does again after a change to its source and
     a rebuild;
   - `scripts/macos-identity.sh "libmorph test"` followed by
     `scripts/macos.sh --identity "libmorph test"` signs with that
     identity (`codesign -dvv` shows `Authority=libmorph test`), and
     `--identity` with a name that doesn't exist stops with the message
     above.

This is a tooling change. libmorph-build and libmorph's public API are
unchanged, so it releases no version.

## Amendment — 2026-12-06 17:39 EST: the app's key namespace, and `--self-signed` in `scripts/macos.sh`

On the owner's instruction of 2026-12-06. The owner approved an app-set
key prefix ("the default shouldn't change in libmorph, it should just be
settable when initializing the application (as the package name already
is) and that should be used for the key name prefix") and, for the
script, "macos.sh should support --self-signed <name> and initialize the
key if not initialized, --regenerate-signing-key to force it". It found
that flankr's test build, ad hoc signed, kept asking for the login
Keychain even after Always Allow, and that the Keychain's dialogs named
`libmorph.dev.flankr.companion`.

1. **The key namespace, a new decision 7.** `MorphApp` gains a provided
   associated constant beside `APP_ID`:

   ```rust
   /// The prefix of the app's key store and secure store items: the
   /// Keychain service on macOS, the Keystore aliases' prefix on Android.
   /// Empty (the default) keeps `libmorph.<APP_ID>`.
   const KEY_NAMESPACE: &'static str = "";
   ```

   - **Empty:** the namespace is `libmorph.<APP_ID>`, exactly as today,
     on every host. Nothing changes for an app that leaves it.
   - **Set:** the namespace is the constant itself, with the same
     cleaning and length limit `namespace` applies today (characters
     other than letters, digits, `.`, `-` and `_` become `_`), but no
     `libmorph.` prefix.
   - **Moving once:** when `KEY_NAMESPACE` is set and the store under it
     holds no items, libmorph moves every item from `libmorph.<APP_ID>`
     to it the first time the app opens its key store or secure store:
     each is read, written under the new namespace, and deleted from the
     old one only after the write succeeds. A failure leaves the old
     item and logs a warning; the next start tries again.
   - **Version:** a provided constant is additive, so this is released
     as libmorph 0.13.1.
2. **`scripts/macos.sh --self-signed <name>`.** This replaces the 15:05
   amendment's item 1 (`scripts/macos-identity.sh`) and item 2's option
   `--identity`. Making the identity moves into `macos.sh`:
   - `--self-signed <name>` signs with the self-signed code-signing
     identity `<name>`. If no valid code-signing identity of that name
     is in the login Keychain (`security find-identity -v -p
     codesigning`), the script makes it first, as the 15:05 amendment's
     item 1 describes: RSA 2048, ten years, `codeSigning`, imported with
     `-T /usr/bin/codesign` and trusted for code signing only, macOS
     asking for the login password once. If it exists, it is used as
     is.
   - `--regenerate-signing-key` (with `--self-signed <name>`) deletes the
     identity `<name>`, its certificate and private key, and makes it
     again. Items allowed under the old identity ask once more each, as
     the 15:05 amendment's item 3 says of ad hoc items.
   - Without `--self-signed`, the identity is `$LIBMORPH_SIGN_IDENTITY`,
     then `SIGN_IDENTITY`, as the 15:05 amendment's item 2 says, with the
     same ad hoc fallback and warning; its message now names
     `scripts/macos.sh --self-signed "<name>"`.
   - An app that copies the script sets `SIGN_IDENTITY` to its own name,
     such as `flankr development`.
3. **Step 6's Done when** becomes:
   - `scripts/macos.sh --self-signed "libmorph development" --open`
     makes the identity on the Mac mini, asking for the login password
     once, and a second run makes nothing new;
   - with the securestore example's old items deleted, a run stores and
     reads its key without a Keychain dialog, and so does a run after a
     change to its source and a rebuild;
   - `--regenerate-signing-key` makes a new certificate of that name
     (`security find-certificate -c <name> -Z` shows a new hash) and
     `codesign -dvv` shows `Authority=libmorph development`.
4. **A new step 7, the key namespace.** Item 1. **Done when:** with
   `KEY_NAMESPACE` set in the securestore example, a run moves its items
   from `libmorph.<APP_ID>` to the new namespace (the Keychain shows them
   under the new service and not the old), a second run finds them there,
   and unit tests cover the empty and set namespaces; libmorph 0.13.1 is
   tagged `v0.13.1`, after checking the tag is unused, and pushed.

Nothing else in the plan changes.

## Amendment — 2026-12-06 17:42 EST: the key namespace without a move, and its default named correctly

On the owner's instruction of 2026-12-06: "as this hasn't been deployed
anywhere, moving the keychain on MacOS is not necessary", and that the
Keychain's dialogs must not name libmorph, "an internal detail of the
software". This corrects and replaces parts of the 17:39 amendment's
item 1 and item 4:

1. **The default, named correctly.** The 17:39 amendment called the
   default `libmorph.<APP_ID>`. It is `libmorph.<SECURE_STORE_ID>` (the
   executable's file stem when `SECURE_STORE_ID` is empty), as
   `secure_store::namespace` builds it today. On macOS it names the
   secure store's Keychain service and the key store's, which is
   `<namespace>.keys`; on Android it names the key store's vault only.
   `KEY_NAMESPACE`, when set, takes its place in each, unprefixed.
2. **No move.** The "Moving once" bullet is dropped. Setting
   `KEY_NAMESPACE` starts an empty store under the new name; items under
   the default stay where they are. Nothing listed in the stores today
   could find them (no layer can list a namespace's items), and no app
   that sets it has been deployed.
3. **Nothing of libmorph's own in the Keychain.** With `KEY_NAMESPACE`
   set, every Keychain service, account and label of the app's items
   comes from the app: its namespace (and `.keys`) and its item and key
   names.
4. **Step 7's Done when** becomes: with `KEY_NAMESPACE` set in the
   securestore example, a run stores and reads its items under the
   example's namespace and `<namespace>.keys`, and no Keychain item or
   dialog of the example contains "libmorph"; unit tests cover the empty
   and set namespaces; libmorph 0.13.1 is tagged `v0.13.1`, after
   checking the tag is unused, and pushed.
