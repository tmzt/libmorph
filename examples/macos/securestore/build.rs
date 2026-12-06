fn main() {
    // Writes target/<profile>/macos/securestore/ (Info.plist and the
    // bundle's name); `libmorph-bundle target/<profile> securestore`, or
    // scripts/macos.sh, makes the .app once the binary is built.
    libmorph_build::macos_app("dev.highbay.libmorph.example.securestore")
        .name("libmorph securestore")
        .binary("securestore")
        .url_scheme("libmorph-securestore")
        .generate()
        .expect("libmorph-build: describing the macOS bundle");
}
