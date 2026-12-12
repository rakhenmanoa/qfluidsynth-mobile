mod app;
mod audio;
mod bridge;
mod storage;

use cxx_qt_lib::{QQmlApplicationEngine, QUrl};

fn main() {
    // Latence PipeWire (comme `PIPEWIRE_LATENCY=128/48000 pw-jack
    // fluidsynth ...`), alignée sur la fréquence et le tampon choisis dans
    // l'application. Posée AVANT toute ouverture ALSA/CPAL pour que le
    // plugin PipeWire hérite de la même valeur ; une valeur explicite de
    // l'environnement de l'utilisateur n'est jamais écrasée.
    if std::env::var_os("PIPEWIRE_LATENCY").is_none() {
        let settings = storage::load().settings;
        // L'application prend possession de la variable : elle la
        // réajustera ensuite, sans écraser une valeur de l'utilisateur.
        audio::PIPEWIRE_LATENCY_OWNS_ENV
            .store(true, std::sync::atomic::Ordering::Relaxed);
        audio::sync_pipewire_latency(audio::AudioConfig {
            sample_rate: settings.sample_rate,
            buffer_frames: settings.buffer_frames,
        });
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
