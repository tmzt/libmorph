fn main() {
    // Writes target/<triple>/<profile>/gradle/libmorph-example-idle-android/
    // (the whole Gradle project; examples/android/build.sh packages it).
    libmorph_build::gradle_project("dev.highbay.libmorph.example.idle")
        .label("libmorph idle")
        .lib_name("idle_android")
        .generate()
        .expect("libmorph-build: generating the Gradle project");
}
