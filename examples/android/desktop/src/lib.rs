//! `examples/desktop.rs` on Android: its resizes on a tablet, in split
//! screen and in DeX, and a hardware keyboard and mouse (plan
//! 20261206_01). On a host this is an empty library.

#[cfg(target_os = "android")]
#[path = "../../../desktop.rs"]
mod desktop;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: libmorph::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("desktop"),
    );
    libmorph::run_android::<desktop::DesktopDemo>(app);
}
