//! `examples/idle.rs` on Android: frames on request, every event one line
//! under the tag `libmorph-idle` (`adb logcat -s libmorph-idle -v raw`),
//! with libmorph's `libmorph::frames` trace beside them. On a host this is
//! an empty library.

#[cfg(target_os = "android")]
#[path = "../../../idle.rs"]
mod idle;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: libmorph::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Trace)
            .with_filter(
                android_logger::FilterBuilder::new()
                    .parse("info,libmorph::frames=trace")
                    .build(),
            )
            .with_tag("libmorph-idle")
            // The lines as they are, for idle_check.sh.
            .format(|out, record| write!(out, "{}", record.args())),
    );
    libmorph::run_android_with::<idle::Idle>(app, idle::launch());
}
