//! Bibliothèque partagée entre le binaire Linux et l'application Android.
//!
//! Le binaire bureau (`src/main.rs`) ne fait qu'appeler cette bibliothèque ;
//! Android s'en sert via `qfluidsynth_android_main` (voir `CMakeLists.txt`
//! android). La couche MIDI est choisie à la compilation par la feature
//! `android-port` : ALSA sur Linux, API Android MIDI (JNI) sur Android.

mod app;
pub mod audio;
pub mod bridge;
pub mod storage;

#[cfg(not(feature = "android-port"))]
pub mod cli;

#[cfg(feature = "android-port")]
pub mod android;

/// Latence PipeWire (comme `PIPEWIRE_LATENCY=128/48000 pw-jack
/// fluidsynth ...`), alignée sur la fréquence et le tampon choisis dans
/// l'application. Posée AVANT toute ouverture ALSA/CPAL pour que le plugin
/// PipeWire hérite de la même valeur ; une valeur explicite de l'environnement
/// de l'utilisateur n'est jamais écrasée.
#[cfg(not(feature = "android-port"))]
pub fn prepare_pipewire_latency(settings: &storage::Settings) {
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

/// Android n'utilise ni PipeWire ni ALSA : aucun réglage d'environnement à
/// poser avant l'ouverture de la sortie AAudio/Oboe.
#[cfg(feature = "android-port")]
pub fn prepare_pipewire_latency(_settings: &storage::Settings) {}

/// Démarre l'application Qt/QML (sans la CLI, réservée au bureau). Appelé
/// par le binaire Linux et par l'entrée native Android.
pub fn run_gui() -> i32 {
    audio::filter_alsa_noise();
    audio::silence_fluidsynth_sdl_warning();
    prepare_pipewire_latency(&storage::load().settings);
    app::create("qfluidsynth-mobile");

    let mut engine = cxx_qt_lib::QQmlApplicationEngine::new();
    if engine.is_null() {
        eprintln!("qfluidsynth-mobile: impossible de créer le moteur QML");
        return 1;
    }
    app::watch_engine(engine.as_ptr() as *mut std::ffi::c_void);
    if let Some(engine) = engine.as_mut() {
        engine.load(&cxx_qt_lib::QUrl::from(
            "qrc:/qt/qml/com/qfluidsynthmobile/qml/Main.qml",
        ));
    }
    if app::qml_load_failed() {
        eprintln!("qfluidsynth-mobile: le chargement de l'interface QML a échoué");
        return 1;
    }
    app::exec()
}

/// Entrée native Android : QtActivity charge la bibliothèque et appelle cette
/// fonction (via `main` C++ de `android_main.cpp`). Le thread Qt est déjà
/// préparé par Qt pour Android ; on réutilise exactement le démarrage QML.
#[cfg(feature = "android-port")]
#[no_mangle]
pub extern "C" fn qfluidsynth_android_main() -> std::os::raw::c_int {
    run_gui()
}
