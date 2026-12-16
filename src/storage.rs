//! Réglages du synthétiseur MIDI et persistance JSON dans le dossier de
//! configuration.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DEFAULT_SOUNDFONTS: &[&str] = &[
    "/usr/share/soundfonts/FluidR3_GM.sf2",
    "/usr/share/soundfonts/FluidR3_GS.sf2",
    "/usr/share/sounds/sf2/FluidR3_GM.sf2",
    "/usr/share/soundfonts/default.sf2",
];

pub fn default_soundfont() -> String {
    #[cfg(feature = "android-port")]
    {
        // Sur Android, le SoundFont GM est embarqué dans l'APK et copié au
        // premier lancement dans le dossier privé (filesDir() de android.rs).
        let candidate = crate::android::files_dir().join("soundfonts/FluidR3_GS.sf2");
        candidate.to_string_lossy().to_string()
    }
    #[cfg(not(feature = "android-port"))]
    {
        DEFAULT_SOUNDFONTS
            .iter()
            .find(|path| Path::new(path).is_file())
            .map(|path| path.to_string())
            .unwrap_or_else(|| "/usr/share/soundfonts/FluidR3_GM.sf2".to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub soundfont: String,
    #[serde(default)]
    pub soundfonts: Vec<String>,
    #[serde(default)]
    pub active_soundfont: usize,
    #[serde(default)]
    pub output_device: String,
    #[serde(default)]
    pub midi_input: String,
    /// Libellé du clavier sélectionné : l'identifiant ALSA change à chaque
    /// rebranchement, le libellé permet de retrouver le même appareil.
    #[serde(default)]
    pub midi_input_label: String,
    #[serde(default = "default_gain")]
    pub gain: f32,
    #[serde(default = "default_local_control")]
    pub local_control: bool,
    /// Reprend automatiquement le clavier sélectionné quand il est
    /// rebranché. Désactivé par défaut et sans effet au démarrage :
    /// l'application ne se connecte jamais toute seule à l'ouverture.
    #[serde(default)]
    pub auto_reconnect: bool,
    pub program: u8,
    /// Banque sf2 du preset courant du canal 0 (0 = mélodique GM,
    /// 9 = rythmes, 128 = batterie/effets). Défaut 0 pour les anciennes
    /// configurations.
    #[serde(default)]
    pub bank: u16,
    /// Options FluidSynth temps réel (onglet « FluidSynth »).
    #[serde(default)]
    pub fx: crate::audio::SynthFxOptions,
    /// Fréquence d'échantillonnage de la sortie audio.
    #[serde(default = "default_sample_rate")]
    pub sample_rate: u32,
    /// Taille du tampon audio en échantillons (latence).
    #[serde(default = "default_buffer_frames")]
    pub buffer_frames: u32,
    /// Interpolation FluidSynth (0, 1, 4 ou 7).
    #[serde(default = "default_interp")]
    pub interp_method: i32,
    /// Threads de rendu FluidSynth (`synth.cpu-cores`).
    #[serde(default = "default_cpu_cores")]
    pub cpu_cores: i32,
    /// Presets d'effets enregistrés par l'utilisateur.
    #[serde(default)]
    pub custom_presets: Vec<CustomPreset>,
}

/// Jeu d'effets nommé, enregistré par l'utilisateur.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomPreset {
    pub name: String,
    pub fx: crate::audio::SynthFxOptions,
}

fn default_interp() -> i32 {
    crate::audio::EngineOptions::default().interp_method
}

fn default_cpu_cores() -> i32 {
    crate::audio::EngineOptions::default().cpu_cores
}

fn default_sample_rate() -> u32 {
    crate::audio::DEFAULT_SAMPLE_RATE
}

fn default_buffer_frames() -> u32 {
    crate::audio::DEFAULT_BUFFER_FRAMES
}

fn default_gain() -> f32 {
    // Aligné sur `fluidsynth -g 5` (échelle FluidSynth directe).
    crate::audio::DEFAULT_GAIN
}

fn default_local_control() -> bool {
    // Activé par défaut : le clavier garde son son direct, comme un
    // instrument branché sur une sono, et il sonne même si le moteur audio
    // n'est pas encore prêt. On le coupe depuis le panneau « Local control »
    // pour n'entendre que FluidSynth (pas de double son) ; le réglage est
    // ensuite persisté comme n'importe quel autre.
    true
}

impl Default for Settings {
    fn default() -> Self {
        let sf = default_soundfont();
        Self {
            soundfont: sf.clone(),
            soundfonts: vec![sf],
            active_soundfont: 0,
            output_device: String::new(),
            midi_input: String::new(),
            midi_input_label: String::new(),
            gain: crate::audio::DEFAULT_GAIN,
            local_control: default_local_control(),
            auto_reconnect: false,
            program: 0,
            bank: 0,
            fx: crate::audio::SynthFxOptions::default(),
            sample_rate: crate::audio::DEFAULT_SAMPLE_RATE,
            buffer_frames: crate::audio::DEFAULT_BUFFER_FRAMES,
            interp_method: crate::audio::EngineOptions::default().interp_method,
            cpu_cores: crate::audio::EngineOptions::default().cpu_cores,
            custom_presets: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ConfigFile {
    pub settings: Settings,
}

const APP_DIR: &str = "qfluidsynth-mobile";
/// Ancien nom de l'application (réveil) : sa configuration reste lue en
/// migration si celle de `qfluidsynth-mobile` n'existe pas encore.
const LEGACY_DIR: &str = "synth-alarm";

fn config_dir_for(name: &str) -> PathBuf {
    #[cfg(feature = "android-port")]
    {
        // Le stockage XDG n'existe pas sur Android : dossier privé fourni par
        // l'activité (Context.getFilesDir()), isolé par l'application.
        let _ = name;
        crate::android::files_dir()
    }
    #[cfg(not(feature = "android-port"))]
    {
        if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(dir).join(name);
        }
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        home.join(".config").join(name)
    }
}

/// Normalise un SoundFont choisi dans l'interface. Sur Android le sélecteur
/// renvoie une URI `content://` : le flux est copié dans le stockage privé
/// (FluidSynth a besoin d'un vrai chemin de fichier). Ailleurs, no-op.
pub fn import_soundfont_path(raw: &str) -> Result<String, String> {
    #[cfg(feature = "android-port")]
    {
        crate::android::import_content_uri(raw)
    }
    #[cfg(not(feature = "android-port"))]
    {
        Ok(raw.to_string())
    }
}

pub fn config_path() -> PathBuf {
    config_dir_for(APP_DIR).join("config.json")
}

fn legacy_config_path() -> PathBuf {
    config_dir_for(LEGACY_DIR).join("config.json")
}

pub fn load_from(path: &Path) -> ConfigFile {
    let mut config: ConfigFile = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    // Migration / tolérance : anciens champs (alarms, volume, snooze…)
    // ignorés par serde, champs manquants remplis par les valeurs par défaut.
    if config.settings.soundfonts.is_empty() {
        config.settings.soundfonts = vec![config.settings.soundfont.clone()];
        config.settings.active_soundfont = 0;
    }
    // Android : une ancienne configuration pointait vers FluidR3_GM.sf2,
    // absent de l'APK. On bascule sur le SoundFont embarqué s'il est présent.
    #[cfg(feature = "android-port")]
    {
        let bundled = default_soundfont();
        let legacy_missing = config.settings.soundfont.is_empty()
            || config.settings.soundfont.ends_with("FluidR3_GM.sf2")
            || config.settings.soundfont.ends_with("FluidR3_GS.sf2");
        if Path::new(&bundled).is_file()
            && !Path::new(&config.settings.soundfont).is_file()
            && legacy_missing
        {
            config.settings.soundfonts.retain(|path| Path::new(path).is_file());
            if !config.settings.soundfonts.iter().any(|path| path == &bundled) {
                config.settings.soundfonts.insert(0, bundled.clone());
            }
            let active = config
                .settings
                .soundfonts
                .iter()
                .position(|path| path == &bundled)
                .unwrap_or(0);
            config.settings.active_soundfont = active;
            config.settings.soundfont = config.settings.soundfonts[active].clone();
        }
    }
    // 0.0 est une valeur légitime (silence) : seule une valeur absurde
    // (négative, NaN, infinie) retombe sur le défaut.
    if !config.settings.gain.is_finite() || config.settings.gain < 0.0 {
        config.settings.gain = crate::audio::DEFAULT_GAIN;
    }
    config.settings.gain = config.settings.gain.min(crate::audio::MAX_GAIN);
    // Programme MIDI borné 0..=127 (u8 lu depuis un JSON retouché à la main
    // peut dépasser) et banque bornée au bank-select 14 bits.
    if config.settings.program > 127 {
        config.settings.program = 127;
    }
    if config.settings.bank > 0x3FFF {
        config.settings.bank = 0x3FFF;
    }
    // L'index du SoundFont actif doit désigner une entrée existante.
    if config.settings.active_soundfont >= config.settings.soundfonts.len() {
        config.settings.active_soundfont = config
            .settings
            .soundfonts
            .len()
            .saturating_sub(1);
    }
    if config.settings.soundfont.is_empty() {
        if let Some(first) = config.settings.soundfonts.first() {
            config.settings.soundfont = first.clone();
        }
    }
    // Bornes FluidSynth : une ancienne valeur hors plage ou NaN venant
    // d'un fichier retouché à la main ne doit pas casser le synthé.
    config.settings.fx = config.settings.fx.clamped();
    let audio = crate::audio::AudioConfig {
        sample_rate: config.settings.sample_rate,
        buffer_frames: config.settings.buffer_frames,
    }
    .clamped();
    config.settings.sample_rate = audio.sample_rate;
    config.settings.buffer_frames = audio.buffer_frames;
    let engine = crate::audio::EngineOptions {
        interp_method: config.settings.interp_method,
        cpu_cores: config.settings.cpu_cores,
    }
    .clamped();
    config.settings.interp_method = engine.interp_method;
    config.settings.cpu_cores = engine.cpu_cores;
    // Un preset utilisateur sans nom ou hors bornes ne doit pas casser la
    // lecture de la configuration.
    config.settings.custom_presets.retain(|preset| !preset.name.trim().is_empty());
    for preset in &mut config.settings.custom_presets {
        preset.fx = preset.fx.clamped();
    }
    config
}

pub fn save_to(path: &Path, config: &ConfigFile) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Impossible de créer {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Sérialisation de la configuration impossible: {e}"))?;
    // Écriture atomique : une coupure ne laisse pas un fichier tronqué.
    // Nom temporaire UNIQUE (processus + horodatage) : deux sauvegardes
    // concurrentes ne se marchent plus dessus, et un reste d'un crash
    // précédent n'est jamais réutilisé comme cible.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = path.with_extension(format!("json.tmp.{}.{}", std::process::id(), stamp));
    {
        use std::io::Write as _;
        let mut file = std::fs::File::create(&tmp)
            .map_err(|e| format!("Impossible d'écrire {}: {e}", tmp.display()))?;
        file.write_all(json.as_bytes())
            .map_err(|e| format!("Impossible d'écrire {}: {e}", tmp.display()))?;
        // fsync du fichier avant le rename : sans cela, une coupure peut
        // laisser un config.json vide ou tronqué malgré le rename atomique.
        file.sync_all()
            .map_err(|e| format!("Impossible de synchroniser {}: {e}", tmp.display()))?;
    }
    std::fs::rename(&tmp, path)
        .map_err(|e| format!("Impossible de remplacer {}: {e}", path.display()))?;
    // fsync du dossier parent pour que le rename lui-même soit durable.
    if let Some(parent) = path.parent() {
        if let Ok(dir) = std::fs::File::open(parent) {
            let _ = dir.sync_all();
        }
    }
    Ok(())
}

pub fn load() -> ConfigFile {
    let path = config_path();
    if path.is_file() {
        return load_from(&path);
    }
    let legacy = legacy_config_path();
    if legacy.is_file() {
        return load_from(&legacy);
    }
    ConfigFile::default()
}

pub fn save(config: &ConfigFile) -> Result<(), String> {
    save_to(&config_path(), config)
}

/// Vérifie qu'un SoundFont peut réellement être chargé par FluidSynth, sans
/// ouvrir de périphérique audio.
pub fn validate_soundfont(path: &str) -> Result<(), String> {
    crate::audio::validate_soundfont(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn temp_path(name: &str) -> PathBuf {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "qfluidsynth-mobile-test-{}-{n}-{name}.json",
            std::process::id()
        ))
    }

    #[test]
    fn roundtrips_settings() {
        let path = temp_path("roundtrip");
        let config = ConfigFile {
            settings: Settings {
                gain: 0.42,
                local_control: false,
                program: 14,
                midi_input: "24:0".to_string(),
                ..Settings::default()
            },
        };
        save_to(&path, &config).unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.settings.program, config.settings.program);
        assert_eq!(loaded.settings.midi_input, "24:0");
        assert!(!loaded.settings.local_control);
        assert!((loaded.settings.gain - 0.42).abs() < f32::EPSILON);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn falls_back_to_defaults_on_a_broken_file() {
        let path = temp_path("broken");
        std::fs::write(&path, "{ definitely not json").unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.settings.program, Settings::default().program);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn tolerates_legacy_alarm_config() {
        // Ancienne configuration du réveil : champs alarms/volume/snooze
        // ignorés, réglages MIDI conservés.
        let path = temp_path("legacy");
        std::fs::write(
            &path,
            r#"{"alarms":[{"id":1,"hour":8,"minute":5}],"settings":{"soundfont":"/x.sf2","soundfonts":["/x.sf2"],"active_soundfont":0,"output_device":"","midi_input":"16:0","gain":1.5,"local_control":false,"program":11,"volume":0.5,"snooze_minutes":7}}"#,
        )
        .unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.settings.midi_input, "16:0");
        assert!(!loaded.settings.local_control);
        assert_eq!(loaded.settings.program, 11);
        assert!((loaded.settings.gain - 1.5).abs() < f32::EPSILON);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn engine_and_custom_presets_roundtrip() {
        let path = temp_path("engine");
        let mut config = ConfigFile::default();
        config.settings.interp_method = 7;
        config.settings.cpu_cores = 4;
        config.settings.custom_presets.push(CustomPreset {
            name: "Ma scène".to_string(),
            fx: crate::audio::SynthFxOptions {
                reverb_on: true,
                reverb_room_size: 0.6,
                ..crate::audio::SynthFxOptions::default()
            },
        });
        save_to(&path, &config).unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.settings.interp_method, 7);
        assert_eq!(loaded.settings.cpu_cores, 4);
        assert_eq!(loaded.settings.custom_presets.len(), 1);
        assert_eq!(loaded.settings.custom_presets[0].name, "Ma scène");
        assert!(loaded.settings.custom_presets[0].fx.reverb_on);

        // Valeurs invalides : interpolation inconnue, nom vide, preset hors bornes.
        std::fs::write(
            &path,
            r#"{"settings":{"interp_method":3,"cpu_cores":99,"custom_presets":[{"name":"  ","fx":{}},{"name":"ok","fx":{"chorus_nr":500}}]}}"#,
        )
        .unwrap();
        let cleaned = load_from(&path);
        assert_eq!(cleaned.settings.interp_method, 4, "interpolation inconnue => défaut");
        assert_eq!(cleaned.settings.cpu_cores, 16);
        assert_eq!(cleaned.settings.custom_presets.len(), 1);
        assert_eq!(cleaned.settings.custom_presets[0].name, "ok");
        assert_eq!(cleaned.settings.custom_presets[0].fx.chorus_nr, 99);
        let _ = std::fs::remove_file(path);
    }

    /// E30 (bornes au chargement) : programme au-delà de 127, banque au-delà
    /// du bank-select 14 bits et index de SoundFont hors liste sont
    /// ramenés à des valeurs sûres plutôt que propagés tels quels.
    #[test]
    fn load_from_bounds_program_bank_and_active_soundfont() {
        let path = temp_path("bounds");
        std::fs::write(
            &path,
            r#"{"settings":{"soundfonts":["/a.sf2","/b.sf2"],"soundfont":"/b.sf2","active_soundfont":99,"program":200,"bank":40000}}"#,
        )
        .unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.settings.program, 127);
        assert_eq!(loaded.settings.bank, 0x3FFF);
        assert_eq!(loaded.settings.active_soundfont, 1, "dernier SoundFont de la liste");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn audio_config_defaults_and_bounds() {
        let path = temp_path("audio-cfg");
        std::fs::write(&path, r#"{"settings":{"program":3}}"#).unwrap();
        let defaults = load_from(&path);
        assert_eq!(defaults.settings.sample_rate, 48_000);
        assert_eq!(defaults.settings.buffer_frames, 128);

        std::fs::write(&path, r#"{"settings":{"sample_rate":5,"buffer_frames":999999}}"#).unwrap();
        let clamped = load_from(&path);
        assert_eq!(clamped.settings.sample_rate, crate::audio::MIN_SAMPLE_RATE);
        assert_eq!(clamped.settings.buffer_frames, crate::audio::MAX_BUFFER_FRAMES);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn keeps_a_zero_gain_and_rejects_absurd_values() {
        let path = temp_path("gain-zero");
        std::fs::write(&path, r#"{"settings":{"gain":0.0}}"#).unwrap();
        let muted = load_from(&path);
        assert!(muted.settings.gain.abs() < f32::EPSILON, "le silence doit être conservé");

        std::fs::write(&path, r#"{"settings":{"gain":-3.5}}"#).unwrap();
        let fixed = load_from(&path);
        assert!((fixed.settings.gain - crate::audio::DEFAULT_GAIN).abs() < f32::EPSILON);

        std::fs::write(&path, r#"{"settings":{"gain":999.0}}"#).unwrap();
        let capped = load_from(&path);
        assert!((capped.settings.gain - crate::audio::MAX_GAIN).abs() < f32::EPSILON);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn roundtrips_fx_options_and_clamps_them() {
        let path = temp_path("fx");
        let mut config = ConfigFile::default();
        config.settings.fx.reverb_on = true;
        config.settings.fx.reverb_room_size = 0.7;
        config.settings.fx.chorus_on = true;
        config.settings.fx.chorus_nr = 7;
        config.settings.fx.chorus_type = 1;
        config.settings.fx.polyphony = 256;
        save_to(&path, &config).unwrap();
        let loaded = load_from(&path);
        assert!(loaded.settings.fx.reverb_on);
        assert!(loaded.settings.fx.chorus_on);
        assert_eq!(loaded.settings.fx.chorus_nr, 7);
        assert_eq!(loaded.settings.fx.chorus_type, 1);
        assert_eq!(loaded.settings.fx.polyphony, 256);
        assert!((loaded.settings.fx.reverb_room_size - 0.7).abs() < 1e-6);

        // Valeurs hors plage d'un fichier retouché : ramenées dans les bornes FluidSynth.
        std::fs::write(
            &path,
            r#"{"settings":{"fx":{"reverb_room_size":9.0,"reverb_width":-4.0,"chorus_nr":500,"chorus_speed":0.0,"polyphony":0}}}"#,
        )
        .unwrap();
        let clamped = load_from(&path);
        assert!((clamped.settings.fx.reverb_room_size - 1.0).abs() < 1e-6);
        assert!((clamped.settings.fx.reverb_width - 0.0).abs() < 1e-6);
        assert_eq!(clamped.settings.fx.chorus_nr, 99);
        assert!((clamped.settings.fx.chorus_speed - 0.1).abs() < 1e-6);
        assert_eq!(clamped.settings.fx.polyphony, 1);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn tolerates_missing_fields_from_older_versions() {
        let path = temp_path("partial");
        std::fs::write(&path, r#"{"settings":{"gain":0.8}}"#).unwrap();
        let loaded = load_from(&path);
        assert!((loaded.settings.gain - 0.8).abs() < f32::EPSILON);
        assert!(loaded.settings.local_control);
        assert!(!loaded.settings.soundfonts.is_empty());
        let _ = std::fs::remove_file(path);
    }
}
