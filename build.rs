use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    // FluidSynth est lié directement (pas de crate de bindings).
    // Linux : pkg-config. Android : la bibliothèque cross-compilée pour le
    // NDK est fournie via FLUIDSYNTH_ANDROID_PREFIX (ou FLUIDSYNTH_LIB_DIR et
    // FLUIDSYNTH_INCLUDE_DIR) ; les bibliothèques nécessaires à FluidSynth
    // (GLib, etc.) doivent être dans le même préfixe ou dans le sysroot NDK.
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "android" {
        let prefix = std::env::var("FLUIDSYNTH_ANDROID_PREFIX").ok();
        let lib_dir = std::env::var("FLUIDSYNTH_LIB_DIR").ok().or_else(|| {
            prefix.as_ref().map(|p| format!("{p}/lib"))
        });
        let include_dir = std::env::var("FLUIDSYNTH_INCLUDE_DIR").ok().or_else(|| {
            prefix.as_ref().map(|p| format!("{p}/include"))
        });
        if let Some(lib_dir) = lib_dir {
            println!("cargo:rustc-link-search=native={lib_dir}");
        }
        if let Some(include_dir) = include_dir {
            println!("cargo:include={include_dir}");
        }
        println!("cargo:rustc-link-lib=fluidsynth");
    } else {
        pkg_config::probe_library("fluidsynth")
            .expect("libfluidsynth introuvable : installez fluidsynth et pkg-config");
    }

    CxxQtBuilder::new_qml_module(
        QmlModule::new("com.qfluidsynthmobile")
            .version(1, 0)
            .qml_file("qml/Main.qml"),
    )
    .qt_module("Qml")
    .qt_module("Quick")
    .qt_module("QuickControls2")
    .qt_module("Gui")
    .cpp_file("src/app.cpp")
    .qrc("assets/assets.qrc")
    .files(["src/bridge.rs"])
    .build();
}
