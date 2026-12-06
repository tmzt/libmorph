//! `ctx.key_vault::<K>()` and `ctx.blob_store()` in a scripted run, over
//! libdevice's memory vault and store: a key made through the vault reads
//! through `key_store`, and the other way round; a blob put through the
//! `BlobStore` reads through the secure store, and the other way round.
//! Needs a GPU adapter; without one the test says so and passes.

#![cfg(all(
    feature = "script",
    feature = "key-vault",
    not(any(target_os = "android", target_arch = "wasm32"))
))]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use libmorph::key_vault::{
    BlobStore, KeyVault, NoiseKey, NoiseKind, NoiseSecret, VaultError, X25519, with_key,
};
use libmorph::script::{OutDir, Script, ScriptRun};
use libmorph::{
    Frame, GpuError, KeyStoreError, MorphApp, MorphContext, MorphError, RenderStatus, SecretKey,
    key_store,
};

/// How many runs reached the end of `init`.
static CHECKED: AtomicUsize = AtomicUsize::new(0);

struct AppNoise;

impl NoiseKind for AppNoise {
    const KIND: &'static str = "libmorph.test.noise.x25519.v1";
}

type Key = X25519<AppNoise>;

/// A fixed peer: the public key of 32 bytes of 0x42.
fn peer() -> [u8; 32] {
    NoiseSecret::from_slice(&[0x42; 32]).unwrap().public()
}

struct Checker;

impl MorphApp for Checker {
    fn init(ctx: &mut MorphContext) -> Self {
        let vault = ctx
            .key_vault::<AppNoise>()
            .expect("a key vault in scripted runs");
        let store = ctx
            .key_store()
            .expect("a key store in scripted runs")
            .clone();

        // Made through the vault, read through the key store.
        let public = vault.generate("vault.made").unwrap();
        assert_eq!(key_store::public::<Key>(&store, "vault.made"), Ok(public));
        assert_eq!(
            key_store::with_key::<Key, _>(&store, "vault.made", SecretKey::public),
            Ok(public)
        );
        let dh = with_key(&vault, "vault.made", |key| key.dh(&peer())).unwrap();
        assert!(dh.is_some());
        assert_eq!(
            key_store::with_key::<Key, _>(&store, "vault.made", |key| key.dh(&peer())),
            Ok(dh)
        );

        // Made through the key store, read through the vault.
        let public = key_store::generate::<Key>(&store, "store.made", 0).unwrap();
        assert_eq!(vault.public("store.made"), Ok(public));
        assert_eq!(
            with_key(&vault, "store.made", |key| key.public()),
            Ok(public)
        );

        // Deleted through one, gone from the other.
        assert_eq!(KeyVault::delete(&vault, "store.made"), Ok(true));
        assert_eq!(
            key_store::public::<Key>(&store, "store.made"),
            Err(KeyStoreError::NotFound)
        );
        assert_eq!(key_store::delete(&store, "vault.made"), Ok(true));
        assert_eq!(vault.public("vault.made"), Err(VaultError::NotFound));

        // Blobs: the same store either way.
        let secure = ctx
            .secure_store()
            .expect("a secure store in scripted runs")
            .clone();
        let blobs: Box<dyn BlobStore> = Box::new(ctx.blob_store().expect("a blob store"));
        blobs.put("remotes", b"[1]").unwrap();
        assert_eq!(secure.get("remotes"), Ok(Some(b"[1]".to_vec())));
        secure.put("remotes", b"[2]").unwrap();
        assert_eq!(blobs.get("remotes"), Ok(Some(b"[2]".to_vec())));
        assert_eq!(blobs.delete("remotes"), Ok(true));
        assert_eq!(secure.get("remotes"), Ok(None));

        CHECKED.fetch_add(1, Ordering::SeqCst);
        Self
    }

    fn update(&mut self, _ctx: &mut MorphContext, _dt: Duration) {}

    fn render(&mut self, _ctx: &mut MorphContext, _frame: &Frame<'_>) -> RenderStatus {
        RenderStatus::Skipped
    }
}

#[test]
fn keys_and_blobs_read_through_both_apis() {
    let dir = std::env::temp_dir().join(format!("libmorph-key-vault-{}", std::process::id()));
    let script = Script::parse("frames 1\n").unwrap();
    let mut spec = libmorph::libdevice::GALAXY_S24;
    (spec.geometry.width, spec.geometry.height) = (16, 32);
    let run = ScriptRun {
        spec,
        out: OutDir::Exact(dir.clone()),
        overlay: false,
        fallback_adapter: false,
        args: vec!["checker".into()],
    };
    match libmorph::script::run::<Checker>(&script, run) {
        Err(MorphError::Gpu(GpuError::Adapter(error))) => {
            eprintln!("skipped: no GPU adapter ({error})");
            return;
        }
        result => drop(result.unwrap()),
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(CHECKED.load(Ordering::SeqCst), 1);
}
