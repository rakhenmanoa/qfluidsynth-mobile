mod app;
mod audio;
mod bridge;
mod cli;
mod storage;

use cxx_qt_lib::{QQmlApplicationEngine, QUrl};
use storage::Settings;

/// Latence PipeWire (comme `PIPEWIRE_LATENCY=128/48000 pw-jack
/// fluidsynth ...`), alignée sur la fréquence et le tampon choisis dans
/// l'application. Posée AVANT toute ouverture ALSA/CPAL pour que le plugin
/// PipeWire hérite de la même valeur ; une valeur explicite de l'environnement
/// de l'utilisateur n'est jamais écrasée.
pub fn prepare_pipewire_latency(settings: &Settings) {
    if std::env::var_os("PIPEWIRE_LATENCY").is_some() {
        return;
    }
    // L'application prend possession de la variable : elle la réajustera
    // ensuite, sans écraser une valeur de l'utilisateur.
    audio::PIPEWIRE_LATENCY_OWNS_ENV.store(true, std::sync::atomic::Ordering::Relaxed);
    audio::sync_pipewire_latency(audio::AudioConfig {
        sample_rate: settings.sample_rate,
        buffer_frames: settings.buffer_frames,
    });
}

fn main() {
    // Libasound traverse les greffons absents (OSS, a52, cartes 2…7) à chaque
    // énumération et écrit ses plaintes directement sur stderr, alors que rien
    // n'est cassé. On filtre ces lignes ; le reste — Qt, FluidSynth, nos
    // propres erreurs — continue d'arriver.
    audio::filter_alsa_noise();
    audio::silence_fluidsynth_sdl_warning();

    // Une commande en ligne de commande (--help, --status, --buffer 256…)
    // s'exécute sans interface ; sans argument, le QML démarre.
    if let Some(code) = cli::run() {
        std::process::exit(code);
    }

    prepare_pipewire_latency(&storage::load().settings);
    app::create("qfluidsynth-mobile");

    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from(
            "qrc:/qt/qml/com/qfluidsynthmobile/qml/Main.qml",
        ));
    }

    std::process::exit(app::exec());
}
