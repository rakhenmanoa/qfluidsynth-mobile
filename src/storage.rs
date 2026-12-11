//! Modèle des alarmes et persistance JSON dans le dossier de configuration.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DEFAULT_SOUNDFONTS: &[&str] = &[
    "/usr/share/soundfonts/FluidR3_GM.sf2",
    "/usr/share/soundfonts/FluidR3_GS.sf2",
    "/usr/share/sounds/sf2/FluidR3_GM.sf2",
    "/usr/share/soundfonts/default.sf2",
];

pub fn default_soundfont() -> String {
    DEFAULT_SOUNDFONTS
        .iter()
        .find(|path| Path::new(path).is_file())
        .map(|path| path.to_string())
        .unwrap_or_else(|| "/usr/share/soundfonts/FluidR3_GM.sf2".to_string())
        .to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Alarm {
    pub id: u64,
    /// Heure locale (0–23).
    pub hour: u8,
    pub minute: u8,
    /// Bit 0 = lundi … bit 6 = dimanche. `0` = alarme unique.
    pub days: u8,
    pub enabled: bool,
    pub label: String,
    /// Programme General MIDI (0–127) du SoundFont.
    pub program: u8,
}

impl Default for Alarm {
    fn default() -> Self {
        Self {
            id: 0,
            hour: 7,
            minute: 0,
            days: 0,
            enabled: true,
            label: "Réveil".to_string(),
            program: 11,
        }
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
    #[serde(default = "default_gain")]
    pub gain: f32,
    #[serde(default = "default_local_control")]
    pub local_control: bool,
    pub program: u8,
    pub volume: f32,
    pub snooze_minutes: i32,
}

fn default_gain() -> f32 {
    1.0
}

fn default_local_control() -> bool {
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
            gain: 1.0,
            local_control: true,
            program: 11,
            volume: 0.8,
            snooze_minutes: 5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ConfigFile {
    pub alarms: Vec<Alarm>,
    pub settings: Settings,
}

fn config_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir).join("synth-alarm");
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".config").join("synth-alarm")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load_from(path: &Path) -> ConfigFile {
    let mut config: ConfigFile = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    // Migration depuis l'ancienne version (un seul SoundFont).
    if config.settings.soundfonts.is_empty() {
        config.settings.soundfonts = vec![config.settings.soundfont.clone()];
        config.settings.active_soundfont = 0;
    }
    if config.settings.gain == 0.0 {
        config.settings.gain = 1.0;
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
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json)
        .map_err(|e| format!("Impossible d'écrire {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path)
        .map_err(|e| format!("Impossible de remplacer {}: {e}", path.display()))?;
    Ok(())
}

pub fn load() -> ConfigFile {
    load_from(&config_path())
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
            "synth-alarm-test-{}-{n}-{name}.json",
            std::process::id()
        ))
    }

    #[test]
    fn roundtrips_alarms_and_settings() {
        let path = temp_path("roundtrip");
        let config = ConfigFile {
            alarms: vec![Alarm {
                id: 3,
                hour: 6,
                minute: 45,
                days: 0b0001_1111,
                enabled: true,
                label: "Debout".to_string(),
                program: 14,
            }],
            settings: Settings {
                volume: 0.42,
                snooze_minutes: 10,
                ..Settings::default()
            },
        };
        save_to(&path, &config).unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.alarms, config.alarms);
        assert_eq!(loaded.settings.program, config.settings.program);
        assert!((loaded.settings.volume - 0.42).abs() < f32::EPSILON);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn falls_back_to_defaults_on_a_broken_file() {
        let path = temp_path("broken");
        std::fs::write(&path, "{ definitely not json").unwrap();
        let loaded = load_from(&path);
        assert!(loaded.alarms.is_empty());
        assert_eq!(loaded.settings.program, Settings::default().program);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn tolerates_missing_fields_from_older_versions() {
        let path = temp_path("partial");
        std::fs::write(&path, r#"{"alarms":[{"id":1,"hour":8,"minute":5}]}"#).unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.alarms.len(), 1);
        assert_eq!(loaded.alarms[0].label, Alarm::default().label);
        assert!(loaded.alarms[0].enabled);
        let _ = std::fs::remove_file(path);
    }
}
