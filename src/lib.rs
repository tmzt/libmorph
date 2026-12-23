//! A unified windowing, graphics and device-emulation shell for `wgpu`
//! applications.
//!
//! Implement [`MorphApp`] and hand it to the runner for the host:
//!
//! * desktop and web: [`run`], driven by `winit`. On desktop the window takes
//!   the exact physical size of the emulated device (`--device <name>`, see
//!   [`libdevice::DEVICE_ARGS_HELP`]) and mouse input arrives as touches.
//! * Android (`mobile` feature): `run_android`, driven by libmobile's
//!   `NativeActivity` loop.
//!
//! The same `wgpu::Device` and `Queue` live for the whole run; only the
//! surface is dropped and recreated across suspend/resume.

mod app;
mod audio;
pub mod battery;
mod build_info;
pub mod camera;
mod clipboard;
mod config;
mod context;
pub mod disk;
mod frames;
mod gpu;
mod input;
pub mod intent;
#[cfg(feature = "key-vault")]
pub mod key_vault;
mod launch;
mod link;
mod log_once;
pub mod media;
mod memory;
mod menu;
mod out_dir;
mod permission;
mod pipeline_cache;
mod runner;
pub mod safe_area;
#[cfg(script_runner)]
mod screenshot;
pub mod script;
mod secure_store;
pub mod service;
pub mod shared_storage;
mod storage;
pub mod system_events;
pub mod text_input;
#[cfg(feature = "desktop")]
mod window;

pub use app::{Frame, MorphApp, Owned, RenderStatus, Resize};
pub use audio::{
    Audio, AudioEvent, AudioSetup, AudioState, AudioStream, CaptureFormat, CaptureMode, Captured,
    OutputFormat, Sink, SinkId, Sound, Source, SourceId, Voice,
};
pub use build_info::BuildInfo;
pub use clipboard::{ClipboardError, ClipboardWrite};
pub use config::{MORPH_ARGS_HELP, MorphError};
pub use context::{AcquireError, AcquiredFrame, MorphContext};
pub use frames::{FramePacing, FrameRequester};
pub use gpu::{
    FeaturesRequest, Gpu, GpuError, GpuEvent, GpuInBackground, LimitFailure, LimitsRequest,
};
pub use input::{Cursor, Key, KeyStatus, Touch, TouchPhase};
pub use intent::Intent;
#[cfg(feature = "secure-store")]
pub use key_store::{
    FLAG_APP_UNLOCK_REQUIRED, FLAG_DEVICE_UNLOCK_REQUIRED, KeyStoreError, SealToken, SecretKey,
    Vault,
};
pub use launch::Launch;
#[cfg(all(feature = "secure-store", not(target_os = "android")))]
pub use libdevice::key_store;
/// The key store (plan `20261022_06_KEY_STORE_PLAN.md`): the active
/// platform crate's engine, re-exported as is. libmobile's on Android,
/// libdevice's elsewhere; the two engines are the same file.
#[cfg(all(feature = "secure-store", target_os = "android"))]
pub use libmobile::key_store;
pub use link::OpenLinkError;
pub use memory::{GpuMemory, MemoryPressure, MemorySample, ProcessMemory, TrimLevel};
pub use menu::{Menus, Modifiers, StandardItem};
pub use permission::{PermissionRequest, Permissions};
pub use safe_area::SafeArea;
pub use script::ScriptReply;
pub use secure_store::{
    MAX_NAME_LEN, MAX_VALUE_LEN, Protection, PutOptions, SecureStore, SecureStoreError,
};
pub use shared_storage::{AllFilesAccess, SharedStorageError};
pub use text_input::{TextAction, TextInputEvent, TextInputOptions, TextKind};

#[cfg(feature = "audio-cpal")]
pub use audio::cpal;
pub use libdevice;
/// The time [`MorphContext::request_frame_at`] takes and
/// [`MorphContext::frame_target`] gives: `std::time::Instant` on every
/// target but wasm32, where it is `web_time`'s.
pub use web_time::Instant;
pub use wgpu;

#[cfg(not(target_os = "android"))]
pub use runner::run;
#[cfg(not(target_os = "android"))]
pub use runner::run_with;
#[cfg(feature = "desktop")]
pub use window::{DesktopWindow, SavedFrame, Window, WindowId, WindowSize};

#[cfg(all(target_os = "android", feature = "mobile"))]
pub use libmobile::android::AndroidApp;
#[cfg(all(target_os = "android", feature = "mobile"))]
pub use runner::{run_android, run_android_with};
