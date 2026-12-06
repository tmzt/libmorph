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
