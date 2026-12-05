---
title: libhardline's vault traits on libmorph's key store, and macOS app bundles through libmorph-build and a script
date: 2026-12-05
status: Draft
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
