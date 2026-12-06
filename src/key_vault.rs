//! libkeychain's key-vault traits over libmorph's stores (feature
//! `key-vault`, plan `20261205_02_DESKTOP_KEYCHAIN_PLAN.md`).
//!
//! The types here are libkeychain's, re-exported: the same libkeychain
//! libdevice and libmobile build on, so there is one copy of the key-store
//! code and one set of traits. An app takes them from the context:
//!
//! * [`MorphContext::key_vault`]: an [`EngineVault`] of [`X25519`] keys of
//!   the app's [`NoiseKind`], over the same [`Vault`](crate::Vault) as
//!   [`MorphContext::key_store`]. A key made through either reads through
//!   the other, so keys an app already sealed as 32 bytes under its kind
//!   read unchanged.
//! * [`MorphContext::blob_store`]: the app's [`SecureStore`], which
//!   implements [`BlobStore`].
//!
//! ```no_run
//! use libmorph::MorphContext;
//! use libmorph::key_vault::{BlobStore, KeyVault, NoiseKind, with_key};
//!
//! struct AppNoise;
//! impl NoiseKind for AppNoise {
//!     const KIND: &'static str = "my.app.noise.x25519.v1";
//! }
//!
//! fn keys(ctx: &MorphContext) {
//!     let vault = ctx.key_vault::<AppNoise>().expect("a key store on this host");
//!     let public = vault.generate("noise.static").unwrap();
//!     assert_eq!(with_key(&vault, "noise.static", |key| key.public()), Ok(public));
//!
//!     let blobs = ctx.blob_store().expect("a secure store on this host");
//!     BlobStore::put(&blobs, "remotes", b"[]").unwrap();
//! }
//! ```
//!
//! [`MorphContext::key_vault`]: crate::MorphContext::key_vault
//! [`MorphContext::key_store`]: crate::MorphContext::key_store
//! [`MorphContext::blob_store`]: crate::MorphContext::blob_store

pub use libkeychain::adapter::{EngineVault, NoiseKind, X25519, vault_error};
pub use libkeychain::vault::{
    BlobStore, KeyVault, MAX_NAME_LEN, MemoryVault, NoiseKey, NoiseSecret, VaultError, check_name,
    with_key,
};

use crate::{SecureStore, SecureStoreError};

/// The secure store as a [`BlobStore`]. Its own methods, which method
/// syntax picks first, give [`SecureStoreError`]; the trait's give
/// [`VaultError`]: `InvalidName`, `DeviceLocked`, `Corrupt` and `Platform`
/// one for one, any other as `Platform` with its text.
impl BlobStore for SecureStore {
    fn get(&self, name: &str) -> Result<Option<Vec<u8>>, VaultError> {
        SecureStore::get(self, name).map_err(blob_error)
    }

    fn put(&self, name: &str, bytes: &[u8]) -> Result<(), VaultError> {
        SecureStore::put(self, name, bytes).map_err(blob_error)
    }

    fn delete(&self, name: &str) -> Result<bool, VaultError> {
        SecureStore::delete(self, name).map_err(blob_error)
    }
}

/// A [`SecureStoreError`] as a [`VaultError`]: the variants they share one
/// for one, any other as `Platform` with its text.
fn blob_error(e: SecureStoreError) -> VaultError {
    match e {
        SecureStoreError::InvalidName => VaultError::InvalidName,
        SecureStoreError::DeviceLocked => VaultError::DeviceLocked,
        SecureStoreError::Corrupt(detail) => VaultError::Corrupt(detail),
        SecureStoreError::Platform(detail) => VaultError::Platform(detail),
        other => VaultError::Platform(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secure_store_errors_map_to_vault_errors() {
        let cases = [
            (SecureStoreError::InvalidName, VaultError::InvalidName),
            (SecureStoreError::DeviceLocked, VaultError::DeviceLocked),
            (
                SecureStoreError::Corrupt("x".into()),
                VaultError::Corrupt("x".into()),
            ),
            (
                SecureStoreError::Platform("p".into()),
                VaultError::Platform("p".into()),
            ),
            (
                SecureStoreError::TooLarge,
                VaultError::Platform(SecureStoreError::TooLarge.to_string()),
            ),
            (
                SecureStoreError::Keystore("k".into()),
                VaultError::Platform("secure store: keystore: k".into()),
            ),
            (
                SecureStoreError::Io("i".into()),
                VaultError::Platform("secure store: io: i".into()),
            ),
        ];
        for (from, to) in cases {
            assert_eq!(blob_error(from), to);
        }
    }

    #[test]
    fn the_secure_store_is_a_blob_store() {
        fn check<T: BlobStore + Clone>() {}
        check::<SecureStore>();
    }

    #[cfg(script_runner)]
    #[test]
    fn a_memory_store_through_the_trait() {
        let store = SecureStore::memory();
        let blobs: &dyn BlobStore = &store;
        assert_eq!(blobs.get("remotes"), Ok(None));
        blobs.put("remotes", b"[]").unwrap();
        assert_eq!(store.get("remotes"), Ok(Some(b"[]".to_vec())));
        assert_eq!(blobs.get(".remotes"), Err(VaultError::InvalidName));
        assert!(matches!(
            blobs.put("big", &vec![0; crate::MAX_VALUE_LEN + 1]),
            Err(VaultError::Platform(_))
        ));
        assert_eq!(blobs.delete("remotes"), Ok(true));
        assert_eq!(blobs.delete("remotes"), Ok(false));
    }
}
