mod app;
mod audio;
mod bridge;
mod storage;

use cxx_qt_lib::{QQmlApplicationEngine, QUrl};

fn main() {
    // Latence PipeWire basse par défaut (comme `PIPEWIRE_LATENCY=128/48000
    // pw-jack fluidsynth ...`). Posée AVANT toute ouverture ALSA/CPAL pour
    // que le plugin PipeWire hérite de la même valeur. Une valeur explicite
    // de l'environnement de l'utilisateur n'est jamais écrasée.
    if std::env::var_os("PIPEWIRE_LATENCY").is_none() {
        std::env::set_var("PIPEWIRE_LATENCY", "128/48000");
    }
    app::create("qfluidsynth-mobile");

    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from(
            "qrc:/qt/qml/com/qfluidsynthmobile/qml/Main.qml",
        ));
    }

    std::process::exit(app::exec());
}
