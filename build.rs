use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    // FluidSynth est lié directement (pas de crate de bindings) : le
    // pkg-config fournit le chemin de la bibliothèque et ses dépendances.
    pkg_config::probe_library("fluidsynth")
        .expect("libfluidsynth introuvable : installez fluidsynth et pkg-config");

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
