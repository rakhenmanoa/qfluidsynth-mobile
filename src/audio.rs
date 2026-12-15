//! Synthèse FluidSynth : clavier MIDI et sortie CPAL.
//!
//! Défauts alignés sur : `PIPEWIRE_LATENCY=128/48000 pw-jack fluidsynth
//! -g 5 -a jack -j -m alsa_seq -o midi.autoconnect=1 -r 48000 -R 0 -C 0`.

#[cfg(not(feature = "android-port"))]
use std::io::Write as _;

pub const DEFAULT_GAIN: f32 = 5.0;
pub const MAX_GAIN: f32 = 10.0;

/// Fréquence d'échantillonnage et tampon par défaut : 128 trames à
/// 48 kHz, soit ~2,7 ms de latence de sortie (comme `PIPEWIRE_LATENCY=128/48000`).
pub const DEFAULT_SAMPLE_RATE: u32 = 48_000;
pub const DEFAULT_BUFFER_FRAMES: u32 = 128;
pub const MIN_SAMPLE_RATE: u32 = 8_000;
pub const MAX_SAMPLE_RATE: u32 = 192_000;
pub const MIN_BUFFER_FRAMES: u32 = 16;
pub const MAX_BUFFER_FRAMES: u32 = 4_096;

/// Réglages de moteur appliqués à la création du synthé FluidSynth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineOptions {
    /// Méthode d'interpolation FluidSynth : 0 = aucune, 1 = linéaire,
    /// 4 = 4e ordre, 7 = 7e ordre (`fluid_synth_set_interp_method`).
    pub interp_method: i32,
    /// `synth.cpu-cores` : threads de rendu FluidSynth.
    pub cpu_cores: i32,
}

impl Default for EngineOptions {
    fn default() -> Self {
        // 4 = interpolation du 4e ordre, valeur par défaut de FluidSynth.
        Self {
            interp_method: 4,
            cpu_cores: 1,
        }
    }
}

impl EngineOptions {
    pub fn clamped(self) -> Self {
        let interp = match self.interp_method {
            0 | 1 | 4 | 7 => self.interp_method,
            _ => 4,
        };
        Self {
            interp_method: interp,
            cpu_cores: self.cpu_cores.clamp(1, 16),
        }
    }
}

/// Compteurs de diagnostic partagés entre le thread audio et l'interface :
/// uniquement des atomiques, aucun verrou dans le callback.
#[derive(Clone, Default)]
pub struct StreamStats {
    pub underruns: Arc<AtomicU64>,
    pub active_voices: Arc<AtomicU32>,
    pub peak_voices: Arc<AtomicU32>,
    /// Trames rendues : si ce compteur n'avance plus, le flux est mort.
    pub frames: Arc<AtomicU64>,
    /// Levé quand le pilote rappelle le gestionnaire d'erreurs en rafale
    /// (`POLLERR` d'ALSA…) : le flux est bon à relancer sans attendre que
    /// les trames s'arrêtent, cpal le rappelant alors en boucle serrée.
    pub fatal: Arc<AtomicBool>,
}

/// Configuration de la sortie audio choisie par l'utilisateur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioConfig {
    pub sample_rate: u32,
    pub buffer_frames: u32,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            sample_rate: DEFAULT_SAMPLE_RATE,
            buffer_frames: DEFAULT_BUFFER_FRAMES,
        }
    }
}

impl AudioConfig {
    pub fn clamped(self) -> Self {
        Self {
            sample_rate: self.sample_rate.clamp(MIN_SAMPLE_RATE, MAX_SAMPLE_RATE),
            buffer_frames: self.buffer_frames.clamp(MIN_BUFFER_FRAMES, MAX_BUFFER_FRAMES),
        }
    }

    /// Latence de sortie en millisecondes (une seule période de tampon).
    pub fn latency_ms(self) -> f32 {
        self.buffer_frames as f32 * 1000.0 / self.sample_rate.max(1) as f32
    }
}

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use ringbuf::traits::{Consumer, Producer, Split};
use ringbuf::{HeapProd, HeapRb};
use std::ffi::CString;
use std::os::raw::{c_char, c_double, c_float, c_int, c_void};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Motif joué par l'aperçu sonore (bouton « Tester »).
const BASE_KEY: u8 = 72;
const TICK_SECONDS: f32 = 0.22;
const NOTE_SECONDS: f32 = 0.15;
const NOTE_VELOCITY: c_int = 104;

const PREVIEW_MOTIF: [i8; 16] = [
    0, 12, 7, 12, 15, 12, 7, 12, 0, 12, 7, 12, 19, 15, 12, 7,
];

/// Options temps réel du synthétiseur FluidSynth (onglet « FluidSynth »,
/// à la qsynth). Appliquées à la création via les réglages `synth.*`,
/// puis en cours de lecture via les setters FluidSynth group -1.
/// `#[serde(default)]` : un objet `fx` partiel (ancienne config, ou champ
/// ajouté plus tard) garde les défauts au lieu de faire échouer la lecture
/// de toute la configuration.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SynthFxOptions {
    pub reverb_on: bool,
    pub reverb_room_size: f64,
    pub reverb_damp: f64,
    pub reverb_level: f64,
    pub reverb_width: f64,
    pub chorus_on: bool,
    pub chorus_nr: i32,
    pub chorus_level: f64,
    pub chorus_speed: f64,
    pub chorus_depth: f64,
    /// 0 = sinusoïde, 1 = triangle (FLUID_CHORUS_MOD_*).
    pub chorus_type: i32,
    pub polyphony: i32,
}

impl SynthFxOptions {
    /// Valeurs de départ FluidSynth 2.4+, effets coupés (comme `-R 0 -C 0`).
    const DEFAULT_BASE: SynthFxOptions = SynthFxOptions {
        reverb_on: false,
        reverb_room_size: 0.2,
        reverb_damp: 0.0,
        reverb_level: 0.9,
        reverb_width: 0.5,
        chorus_on: false,
        chorus_nr: 3,
        chorus_level: 0.6,
        chorus_speed: 0.2,
        chorus_depth: 4.25,
        chorus_type: 0,
        polyphony: 64,
    };
}

impl Default for SynthFxOptions {
    fn default() -> Self {
        // Défauts utilisateur alignés `-R 0 -C 0` : effets coupés au
        // premier lancement, paramètres aux valeurs FluidSynth 2.4+.
        Self::DEFAULT_BASE
    }
}

impl SynthFxOptions {
    /// Borne chaque valeur dans la plage acceptée par FluidSynth 2.x.
    pub fn clamped(self) -> Self {
        Self {
            reverb_room_size: self.reverb_room_size.clamp(0.0, 1.0),
            reverb_damp: self.reverb_damp.clamp(0.0, 1.0),
            reverb_level: self.reverb_level.clamp(0.0, 1.0),
            reverb_width: self.reverb_width.clamp(0.0, 100.0),
            chorus_nr: self.chorus_nr.clamp(0, 99),
            chorus_level: self.chorus_level.clamp(0.0, 10.0),
            chorus_speed: self.chorus_speed.clamp(0.1, 5.0),
            chorus_depth: self.chorus_depth.clamp(0.0, 256.0),
            chorus_type: self.chorus_type.clamp(0, 1),
            polyphony: self.polyphony.clamp(1, 1024),
            ..self
        }
    }
}

/// Préréglage d'effets proposé en un clic dans l'onglet « FluidSynth ».
/// La polyphonie n'y est pas définie : le préréglage la conserve.
pub struct FxPreset {
    pub name: &'static str,
    pub description: &'static str,
    pub options: SynthFxOptions,
}

pub const FX_PRESETS: &[FxPreset] = &[
    FxPreset {
        name: "Sec",
        description: "Aucun effet, son direct du SoundFont.",
        options: SynthFxOptions {
            reverb_on: false,
            chorus_on: false,
            ..SynthFxOptions::DEFAULT_BASE
        },
    },
    FxPreset {
        name: "Hall",
        description: "Grande réverbération, longue et aérée.",
        options: SynthFxOptions {
            reverb_on: true,
            reverb_room_size: 0.85,
            reverb_damp: 0.35,
            reverb_level: 0.8,
            reverb_width: 1.0,
            chorus_on: false,
            ..SynthFxOptions::DEFAULT_BASE
        },
    },
    FxPreset {
        name: "Chorus large",
        description: "Chorus ample à 5 voix, sans réverbération.",
        options: SynthFxOptions {
            reverb_on: false,
            chorus_on: true,
            chorus_nr: 5,
            chorus_level: 2.0,
            chorus_speed: 0.3,
            chorus_depth: 8.0,
            chorus_type: 0,
            ..SynthFxOptions::DEFAULT_BASE
        },
    },
];

#[derive(Clone, Copy)]
pub enum AudioCommand {
    StartPreview {
        bank: u16,
        program: u8,
        seconds: f32,
    },
    StopPreview,
    MidiNoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    MidiNoteOff {
        channel: u8,
        note: u8,
    },
    MidiProgramChange {
        channel: u8,
        bank: u16,
        program: u8,
    },
    MidiAllNotesOff,
    MidiControlChange {
        channel: u8,
        param: u8,
        value: u8,
    },
    SetActiveSoundfont(usize),
    SetGain(f32),
    SetFxOptions(SynthFxOptions),
}

#[repr(C)]
struct FluidSettings {
    _private: [u8; 0],
}
#[repr(C)]
struct FluidSynth {
    _private: [u8; 0],
}
#[repr(C)]
struct FluidSfont {
    _private: [u8; 0],
}
#[repr(C)]
struct FluidPreset {
    _private: [u8; 0],
}

type FluidLogFn = unsafe extern "C" fn(c_int, *const c_char, *mut c_void);

extern "C" {
    fn fluid_set_log_function(level: c_int, fun: Option<FluidLogFn>, data: *mut c_void) -> Option<FluidLogFn>;
    fn fluid_default_log_function(level: c_int, message: *const c_char, data: *mut c_void);
    fn new_fluid_settings() -> *mut FluidSettings;
    fn delete_fluid_settings(settings: *mut FluidSettings);
    fn fluid_settings_setnum(settings: *mut FluidSettings, name: *const c_char, value: c_double) -> c_int;
    fn fluid_settings_setint(settings: *mut FluidSettings, name: *const c_char, value: c_int) -> c_int;
    fn new_fluid_synth(settings: *mut FluidSettings) -> *mut FluidSynth;
    fn delete_fluid_synth(synth: *mut FluidSynth);
    fn fluid_synth_sfload(synth: *mut FluidSynth, filename: *const c_char, reset_presets: c_int) -> c_int;
    fn fluid_synth_get_sfont_by_id(synth: *mut FluidSynth, id: c_int) -> *mut FluidSfont;
    fn fluid_sfont_iteration_start(sfont: *mut FluidSfont);
    fn fluid_sfont_iteration_next(sfont: *mut FluidSfont) -> *mut FluidPreset;
    fn fluid_preset_get_name(preset: *mut FluidPreset) -> *const c_char;
    fn fluid_preset_get_banknum(preset: *mut FluidPreset) -> c_int;
    fn fluid_preset_get_num(preset: *mut FluidPreset) -> c_int;
    fn fluid_synth_program_select(synth: *mut FluidSynth, chan: c_int, sfont_id: c_int, bank_num: c_int, preset_num: c_int) -> c_int;
    fn fluid_synth_noteon(synth: *mut FluidSynth, chan: c_int, key: c_int, vel: c_int) -> c_int;
    fn fluid_synth_noteoff(synth: *mut FluidSynth, chan: c_int, key: c_int) -> c_int;
    fn fluid_synth_all_sounds_off(synth: *mut FluidSynth, chan: c_int) -> c_int;
    fn fluid_synth_cc(synth: *mut FluidSynth, chan: c_int, ctrl: c_int, val: c_int) -> c_int;
    fn fluid_synth_set_gain(synth: *mut FluidSynth, gain: c_float);
    fn fluid_synth_reverb_on(synth: *mut FluidSynth, fx_group: c_int, on: c_int) -> c_int;
    fn fluid_synth_set_reverb_group_roomsize(synth: *mut FluidSynth, fx_group: c_int, roomsize: c_double) -> c_int;
    fn fluid_synth_set_reverb_group_damp(synth: *mut FluidSynth, fx_group: c_int, damp: c_double) -> c_int;
    fn fluid_synth_set_reverb_group_width(synth: *mut FluidSynth, fx_group: c_int, width: c_double) -> c_int;
    fn fluid_synth_set_reverb_group_level(synth: *mut FluidSynth, fx_group: c_int, level: c_double) -> c_int;
    fn fluid_synth_chorus_on(synth: *mut FluidSynth, fx_group: c_int, on: c_int) -> c_int;
    fn fluid_synth_set_chorus_group_nr(synth: *mut FluidSynth, fx_group: c_int, nr: c_int) -> c_int;
    fn fluid_synth_set_chorus_group_level(synth: *mut FluidSynth, fx_group: c_int, level: c_double) -> c_int;
    fn fluid_synth_set_chorus_group_speed(synth: *mut FluidSynth, fx_group: c_int, speed: c_double) -> c_int;
    fn fluid_synth_set_chorus_group_depth(synth: *mut FluidSynth, fx_group: c_int, depth: c_double) -> c_int;
    fn fluid_synth_set_chorus_group_type(synth: *mut FluidSynth, fx_group: c_int, ty: c_int) -> c_int;
    fn fluid_synth_set_polyphony(synth: *mut FluidSynth, polyphony: c_int) -> c_int;
    fn fluid_synth_set_interp_method(synth: *mut FluidSynth, chan: c_int, interp_method: c_int) -> c_int;
    fn fluid_synth_get_active_voice_count(synth: *mut FluidSynth) -> c_int;
    fn fluid_synth_write_s16(synth: *mut FluidSynth, len: c_int, lout: *mut c_void, loff: c_int, lincr: c_int, rout: *mut c_void, roff: c_int, rincr: c_int) -> c_int;
}

// Getters utilisés uniquement pour vérifier, en test, que les réglages
// atteignent réellement le moteur FluidSynth.
#[cfg(test)]
extern "C" {
    fn fluid_synth_get_reverb_roomsize(synth: *mut FluidSynth) -> c_double;
    fn fluid_synth_get_chorus_nr(synth: *mut FluidSynth) -> c_int;
    fn fluid_synth_get_chorus_type(synth: *mut FluidSynth) -> c_int;
    fn fluid_synth_get_polyphony(synth: *mut FluidSynth) -> c_int;
}

struct Fluid {
    synth: *mut FluidSynth,
    settings: *mut FluidSettings,
    sfont_ids: Vec<i32>,
    active: usize,
}

unsafe impl Send for Fluid {}

impl Drop for Fluid {
    fn drop(&mut self) {
        unsafe {
            if !self.synth.is_null() {
                for ch in 0..16 {
                    fluid_synth_all_sounds_off(self.synth, ch);
                }
                delete_fluid_synth(self.synth);
            }
            if !self.settings.is_null() {
                delete_fluid_settings(self.settings);
            }
        }
    }
}

fn set_num(settings: *mut FluidSettings, name: &str, value: f64) {
    if let Ok(name) = CString::new(name) {
        unsafe { fluid_settings_setnum(settings, name.as_ptr(), value); }
    }
}
fn set_int(settings: *mut FluidSettings, name: &str, value: i32) {
    if let Ok(name) = CString::new(name) {
        unsafe { fluid_settings_setint(settings, name.as_ptr(), value); }
    }
}

fn create_fluid(
    soundfonts: &[String],
    active: usize,
    sample_rate: u32,
    fx: &SynthFxOptions,
    engine: EngineOptions,
) -> Result<Fluid, String> {
    if soundfonts.is_empty() {
        return Err("Aucun SoundFont chargé".to_string());
    }
    unsafe {
        let settings = new_fluid_settings();
        if settings.is_null() {
            return Err("FluidSynth n'a pas pu créer ses réglages".to_string());
        }
        let fx = fx.clamped();
        set_num(settings, "synth.sample-rate", sample_rate as f64);
        set_num(settings, "synth.gain", DEFAULT_GAIN as f64);
        set_int(settings, "synth.polyphony", fx.polyphony);
        set_int(settings, "synth.reverb.active", fx.reverb_on as i32);
        set_num(settings, "synth.reverb.room-size", fx.reverb_room_size);
        set_num(settings, "synth.reverb.damp", fx.reverb_damp);
        set_num(settings, "synth.reverb.width", fx.reverb_width);
        set_num(settings, "synth.reverb.level", fx.reverb_level);
        set_int(settings, "synth.chorus.active", fx.chorus_on as i32);
        set_int(settings, "synth.chorus.nr", fx.chorus_nr);
        set_num(settings, "synth.chorus.level", fx.chorus_level);
        set_num(settings, "synth.chorus.speed", fx.chorus_speed);
        set_num(settings, "synth.chorus.depth", fx.chorus_depth);
        // Pas de réglage `synth.chorus.type` dans FluidSynth : le type de
        // modulation passe uniquement par apply_fx() après création.

        set_int(settings, "synth.cpu-cores", engine.clamped().cpu_cores);

        let synth = new_fluid_synth(settings);
        if synth.is_null() {
            delete_fluid_settings(settings);
            return Err("FluidSynth n'a pas pu être initialisé".to_string());
        }
        // L'interpolation n'a pas de réglage `synth.*` : elle se règle par
        // API, sur tous les canaux (-1).
        fluid_synth_set_interp_method(synth, -1, engine.clamped().interp_method);

        let mut ids = Vec::with_capacity(soundfonts.len());
        for path in soundfonts {
            if !Path::new(path).is_file() {
                ids.push(-1);
                continue;
            }
            // Un chemin avec un NUL ne peut pas être chargé : on le marque
            // invalide (-1) plutôt que de sortir en erreur, ce qui fuyait
            // le synthétiseur et les réglages déjà créés.
            let Ok(cpath) = CString::new(path.as_str()) else {
                ids.push(-1);
                continue;
            };
            let id = fluid_synth_sfload(synth, cpath.as_ptr(), 1);
            ids.push(id);
        }
        if ids.iter().all(|id| *id < 0) {
            delete_fluid_synth(synth);
            delete_fluid_settings(settings);
            return Err("Aucun SoundFont valide".to_string());
        }

        let mut fluid = Fluid {
            synth,
            settings,
            sfont_ids: ids,
            active: active.min(soundfonts.len().saturating_sub(1)),
        };
        // Clamp active to a valid sfont.
        while fluid.active < fluid.sfont_ids.len() && fluid.sfont_ids[fluid.active] < 0 {
            fluid.active += 1;
            if fluid.active >= fluid.sfont_ids.len() {
                fluid.active = 0;
                break;
            }
        }
        Ok(fluid)
    }
}

pub fn validate_soundfont(path: &str) -> Result<(), String> {
    create_fluid(
        &[path.to_string()],
        0,
        48_000,
        &SynthFxOptions::default(),
        EngineOptions::default(),
    )
    .map(|_| ())
}

/// Décode un nom de preset sf2 en CP1252 (l'encodage historique du format)
/// vers l'UTF-8 : au-delà de l'ASCII, seul l'intervalle 0x80–0x9F diffère du
/// Latin-1. Sans cela, « Flûte 8' » s'afficherait « Fl�te 8' ».
fn decode_cp1252(bytes: &[u8]) -> String {
    const CP1252_80_9F: [char; 32] = [
        '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}',
        '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}',
        '\u{017D}', '\u{008F}', '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}',
        '\u{2022}', '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}',
        '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
    ];
    bytes.iter().map(|&b| {
        if (0x80..=0x9F).contains(&b) { CP1252_80_9F[(b - 0x80) as usize] } else { b as char }
    }).collect()
}

/// Un preset énuméré : nom, banque sf2 et numéro de programme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sf2Preset {
    pub name: String,
    pub bank: u16,
    pub program: u8,
}

/// Banques exposées dans l'interface : 0 = instruments mélodiques GM,
/// 9 = rythmes (une seule entrée « Burst Noise » dans FluidR3_GM),
/// 128 = batterie et effets sonores. Les autres banques (8, 16…) restent
/// présentes dans le fichier mais ne sont pas proposées.
pub const EXPOSED_BANKS: [u16; 3] = [0, 9, 128];

/// Énumère les presets d'un SoundFont pour peupler les menus de
/// l'interface. Seules les banques 0, 9 et 128 sont retenues ; les
/// programmes restent dans 0..=127 (le numéro MIDI est sur 7 bits, même
/// pour la banque 128 dont les kits portent les numéros 0, 1, 2…).
pub fn list_soundfont_presets(path: &str) -> Vec<Sf2Preset> {
    let fluid = match create_fluid(
        &[path.to_string()],
        0,
        48_000,
        &SynthFxOptions::default(),
        EngineOptions::default(),
    ) {
        Ok(f) => f,
        Err(_) => return Vec::new(),
    };
    let mut out = Vec::new();
    unsafe {
        let id = fluid.sfont_ids.first().copied().unwrap_or(-1);
        if id >= 0 {
            let sfont = fluid_synth_get_sfont_by_id(fluid.synth, id);
            if !sfont.is_null() {
                fluid_sfont_iteration_start(sfont);
                loop {
                    let preset = fluid_sfont_iteration_next(sfont);
                    if preset.is_null() {
                        break;
                    }
                    let bank = fluid_preset_get_banknum(preset);
                    if bank < 0 || !EXPOSED_BANKS.contains(&(bank as u16)) {
                        continue;
                    }
                    let num = fluid_preset_get_num(preset);
                    if !(0..=127).contains(&num) {
                        continue;
                    }
                    let name_ptr = fluid_preset_get_name(preset);
                    let name = if name_ptr.is_null() {
                        format!("Programme {num}")
                    } else {
                        // Les noms sf2 sont en CP1252, pas en UTF-8 :
                        // from_utf8_lossy du nom « Flûte 8' » donnerait
                        // « Fl�te 8' ». On tente d'abord l'UTF-8 (les sons
                        // récents y sont), puis le CP1252 en repli.
                        let bytes = std::ffi::CStr::from_ptr(name_ptr).to_bytes();
                        match std::str::from_utf8(bytes) {
                            Ok(text) => text.trim().to_string(),
                            Err(_) => decode_cp1252(bytes).trim().to_string(),
                        }
                    };
                    out.push(Sf2Preset { name, bank: bank as u16, program: num as u8 });
                }
            }
        }
    }
    // Un couple (banque, programme) ne doit apparaître qu'une fois
    // (le premier rencontré) : tri par banque puis par programme, comme
    // l'ordre des menus de l'interface.
    out.sort_by_key(|preset| (preset.bank, preset.program));
    out.dedup_by_key(|preset| (preset.bank, preset.program));
    // `fluid` est libéré ici (Drop).
    drop(fluid);
    out
}

/// Libasound écrit ses diagnostics directement sur stderr, sans passer par
/// nous : au démarrage et à chaque tentative de sortie, il traverse les
/// greffons absents (OSS, a52, cartes inexistantes) et noierait le journal
/// sous des lignes sans gravité. stderr passe donc par un filtre qui laisse
/// tout passer — Qt, FluidSynth, nos propres messages — sauf les lignes
/// `ALSA lib`.
/// `QFLUIDSYNTH_ALSA_LOGS=1` les rétablit pour le diagnostic matériel.
#[cfg(not(feature = "android-port"))]
pub fn filter_alsa_noise() {
    if std::env::var_os("QFLUIDSYNTH_ALSA_LOGS").is_some() {
        return;
    }
    unsafe {
        let mut fds = [0 as libc::c_int; 2];
        if libc::pipe(fds.as_mut_ptr()) != 0 {
            return;
        }
        let (read_fd, write_fd) = (fds[0], fds[1]);
        let saved = libc::dup(libc::STDERR_FILENO);
        if saved < 0 || libc::dup2(write_fd, libc::STDERR_FILENO) < 0 {
            libc::close(read_fd);
            libc::close(write_fd);
            if saved >= 0 {
                libc::close(saved);
            }
            return;
        }
        libc::close(write_fd);
        // Le filtre lit le tube et réécrit sur le stderr d'origine ; le tube
        // ne déborde jamais tant que ce thread vit.
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, Write};
            use std::os::fd::FromRawFd as _;
            let input = std::fs::File::from_raw_fd(read_fd);
            let mut output = std::fs::File::from_raw_fd(saved);
            // Octets bruts plutôt que `lines()` (UTF-8) : une ligne non-UTF8
            // ne doit pas tuer le filtre, sinon le tube déborde et le
            // producteur stderr se bloque. On retire juste le '\n' final
            // pour tester le préfixe, on réécrit la ligne telle quelle.
            let mut reader = BufReader::new(input);
            loop {
                let mut raw: Vec<u8> = Vec::new();
                match reader.read_until(b'\n', &mut raw) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                let line: &[u8] = match raw.last() {
                    Some(b'\n') => &raw[..raw.len() - 1],
                    _ => &raw,
                };
                if line.starts_with(b"ALSA lib ") {
                    continue;
                }
                if output.write_all(&raw).is_err() {
                    break;
                }
                if raw.last() != Some(&b'\n') && output.write_all(b"\n").is_err() {
                    break;
                }
                let _ = output.flush();
            }
        });
    }
}

/// Le pilote audio de FluidSynth n'est pas utilisé : CPAL sort le son et nous
/// ne demandons à FluidSynth que la synthèse. Au démarrage, la création des
/// réglages enregistre pourtant les pilotes compilés et SDL3 se plaint de
/// n'être « pas initialisé » — un avertissement sans objet, qui ferait croire
/// à une panne. On le retire à la source, en gardant tous les autres
/// avertissements de FluidSynth.
pub fn silence_fluidsynth_sdl_warning() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        // FLUID_WARN = 2 : seuls les avertissements sont filtrés, paniques et
        // erreurs gardent le gestionnaire par défaut.
        fluid_set_log_function(2, Some(fluidsynth_warning), std::ptr::null_mut());
    });
}

unsafe extern "C" fn fluidsynth_warning(level: c_int, message: *const c_char, data: *mut c_void) {
    if !message.is_null() {
        let text = std::ffi::CStr::from_ptr(message).to_string_lossy();
        if text.contains("SDL3 not initialized") {
            return;
        }
    }
    fluid_default_log_function(level, message, data);
}

pub fn list_output_devices() -> Vec<String> {
    let host = cpal::default_host();
    host.output_devices().map(|it| it.map(|d| d.name().unwrap_or_default()).collect()).unwrap_or_default()
}

#[cfg(not(feature = "android-port"))]
pub fn list_midi_inputs() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (hw, label) in list_rawmidi_ports() {
        out.push((format!("raw:{hw}"), label));
    }
    let seq = match alsa::seq::Seq::open(None, None, true) {
        Ok(s) => s,
        Err(_) => return out,
    };
    let _ = seq.set_client_name(c"qfluidsynth-mobile");
    for client in alsa::seq::ClientIter::new(&seq) {
        let cid = client.get_client();
        // System (0) et Midi Through (14) ne sont pas des claviers : les
        // proposer comme entrée n'aurait aucun sens.
        if cid <= 14 {
            continue;
        }
        let cname = client.get_name().unwrap_or("?").to_string();
        for port in alsa::seq::PortIter::new(&seq, cid) {
            let caps = port.get_capability();
            if caps.contains(alsa::seq::PortCap::READ) && caps.contains(alsa::seq::PortCap::SUBS_READ) {
                let pid = port.get_port();
                let pname = port.get_name().unwrap_or("?").to_string();
                out.push((format!("{}:{}", cid, pid), format!("{} - {}", cname, pname)));
            }
        }
    }
    out
}

/// Surveille les annonces du séquenceur ALSA (`System:Announce`) et lève
/// `changed` dès qu'un port ou un client MIDI apparaît ou disparaît. Permet
/// de rafraîchir la liste sans bouton.
///
/// Le fil vit aussi longtemps que l'application : la lecture ALSA est
/// bloquante (c'est le seul mode où les annonces arrivent réellement).
#[cfg(not(feature = "android-port"))]
pub fn watch_device_changes(changed: Arc<std::sync::atomic::AtomicBool>) {
    use alsa::seq::{Addr, EventType, PortCap, PortSubscribe, PortType, Seq};
    let seq = match Seq::open(None, None, true) {
        Ok(seq) => seq,
        Err(_) => return,
    };
    let _ = seq.set_client_name(c"qfluidsynth-mobile watch");
    // Port de *destination* (WRITE | SUBS_WRITE) : c'est le sens dans lequel
    // les annonces arrivent. Avec READ | SUBS_READ l'abonnement réussit mais
    // aucun événement n'est livré.
    let port = match seq.create_simple_port(
        c"qfluidsynth-mobile watch",
        PortCap::WRITE | PortCap::SUBS_WRITE,
        PortType::APPLICATION,
    ) {
        Ok(port) => port,
        Err(_) => return,
    };
    let our_client = match seq.client_id() {
        Ok(client) => client,
        Err(_) => return,
    };
    let subscribe = match PortSubscribe::empty() {
        Ok(subscribe) => subscribe,
        Err(_) => return,
    };
    // 0:1 = System:Announce.
    subscribe.set_sender(Addr { client: 0, port: 1 });
    subscribe.set_dest(Addr {
        client: our_client,
        port,
    });
    if seq.subscribe_port(&subscribe).is_err() {
        return;
    }

    let mut input = seq.input();
    loop {
        // `true` est indispensable : sans lecture effective côté noyau, la
        // file locale reste vide et aucune annonce n'arrive.
        match input.event_input_pending(true) {
            Ok(n) if n > 0 => {
                if let Ok(event) = input.event_input() {
                    match event.get_type() {
                        EventType::PortStart
                        | EventType::PortExit
                        | EventType::ClientStart
                        | EventType::ClientExit => {
                            changed.store(true, Ordering::Relaxed);
                        }
                        _ => {}
                    }
                }
            }
            _ => std::thread::sleep(std::time::Duration::from_millis(200)),
        }
    }
}

/// Ports RawMIDI matériels (`hw:N,0,0`) avec nom de carte (ex. Yamaha).
#[cfg(not(feature = "android-port"))]
pub fn list_rawmidi_ports() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for card_idx in 0..8u32 {
        let ctl_name = format!("hw:{card_idx}");
        let ctl = match alsa::ctl::Ctl::new(&ctl_name, true) {
            Ok(c) => c,
            Err(_) => continue,
        };
        let card_name = ctl.card_info().ok().and_then(|info| info.get_longname().or_else(|_| info.get_name()).ok().map(|s| s.to_string())).unwrap_or_else(|| format!("Carte {card_idx}"));
        let mut count = 0usize;
        for item in alsa::rawmidi::Iter::new(&ctl) {
            if item.is_err() { break; }
            count += 1;
        }
        if count == 0 { continue; }
        out.push((format!("{card_idx},0,0"), format!("{card_name} (hw:{card_idx},0,0)")));
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalControlTarget {
    Seq { client: i32, port: i32, label: String },
    Raw { hw: String, label: String },
}

#[cfg(not(feature = "android-port"))]
pub fn resolve_local_control_target(port_id: &str) -> Result<LocalControlTarget, String> {
    if let Some(hw) = port_id.strip_prefix("raw:") {
        let hw = hw.strip_prefix("hw:").unwrap_or(hw).to_string();
        validate_hw_port(&hw)?;
        return Ok(LocalControlTarget::Raw { label: format!("hw:{hw}"), hw });
    }
    let parts: Vec<&str> = port_id.split(':').collect();
    if parts.len() != 2 { return Err("Identifiant de port MIDI invalide".to_string()); }
    let client_id: i32 = parts[0].parse().map_err(|_| "Client MIDI invalide".to_string())?;
    let port_num: i32 = parts[1].parse().map_err(|_| "Port MIDI invalide".to_string())?;
    let seq = alsa::seq::Seq::open(None, Some(alsa::Direction::Playback), true).map_err(|e| format!("Impossible d'ouvrir le séquenceur ALSA : {e}"))?;
    let _ = seq.set_client_name(c"qfluidsynth-mobile");
    let client_name = seq.get_any_client_info(client_id).ok().and_then(|info| info.get_name().ok().map(|s| s.to_string())).unwrap_or_else(|| format!("client {client_id}"));
    let mut writable: Option<i32> = None;
    for port in alsa::seq::PortIter::new(&seq, client_id) {
        if port.get_capability().contains(alsa::seq::PortCap::WRITE) { writable = Some(port.get_port()); break; }
    }
    let dest_port = writable.unwrap_or(port_num);
    Ok(LocalControlTarget::Seq { client: client_id, port: dest_port, label: format!("{client_name} ({client_id}:{dest_port})") })
}

#[cfg(not(feature = "android-port"))]
fn validate_hw_port(hw: &str) -> Result<(), String> {
    let card: i32 = hw.split(',').next().ok_or_else(|| "Port RawMIDI invalide".to_string())?.parse().map_err(|_| "Port RawMIDI invalide".to_string())?;
    if !(0..16).contains(&card) { return Err("Port RawMIDI invalide".to_string()); }
    Ok(())
}

#[cfg(not(feature = "android-port"))]
fn send_via_rawmidi(hw: &str, bytes: &[u8; 3]) -> Result<(), String> {
    let name = format!("hw:{hw}");
    let raw = alsa::rawmidi::Rawmidi::new(&name, alsa::Direction::Playback, false).map_err(|e| format!("Impossible d'ouvrir {name} : {e}"))?;
    raw.io().write_all(bytes).map_err(|e| format!("Écriture RawMIDI vers {name} impossible : {e}"))?;
    raw.drain().map_err(|e| format!("Vidange RawMIDI {name} impossible : {e}"))?;
    Ok(())
}

#[cfg(not(feature = "android-port"))]
fn send_via_amidi(hw: &str, bytes: &[u8; 3]) -> Result<(), String> {
    let hex = format!("{:02X} {:02X} {:02X}", bytes[0], bytes[1], bytes[2]);
    let port = format!("hw:{hw}");
    // Délai borné (5 s) : un `amidi` bloqué sur un port mort ne doit pas
    // figer l'appelant indéfiniment. `Child::wait` n'a pas de variante à
    // délai dans std : on surveille l'enfant par sondages courts et on le
    // tue à l'expiration, en lisant sa sortie ensuite.
    let mut child = std::process::Command::new("amidi")
        .args(["-p", &port, "-S", &hex])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Lancement de amidi impossible : {e}"))?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(_status)) => break,
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("amidi -p {port} -S \"{hex}\" a dépassé le délai de 5 s et a été interrompu"));
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(e) => return Err(format!("Suivi de amidi impossible : {e}")),
        }
    }
    let output = child.wait_with_output().map_err(|e| format!("Lecture de la sortie de amidi impossible : {e}"))?;
    if output.status.success() { Ok(()) } else { let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string(); Err(format!("amidi -p {port} -S \"{hex}\" a échoué ({}) : {stderr}", output.status)) }
}

#[cfg(not(feature = "android-port"))]
fn raw_fallback_for_seq_client(_client: i32, bytes: &[u8; 3]) -> Result<String, String> {
    // Repli sur les ports RawMIDI *réellement détectés* (jamais un numéro de
    // carte deviné depuis l'id sequencer, sans rapport avec le bus ALSA).
    // Priorité au port dont le nom de carte contient « Yamaha ».
    let mut ports = list_rawmidi_ports();
    if ports.is_empty() {
        return Err("aucun port RawMIDI détecté (amidi -l vide)".to_string());
    }
    ports.sort_by_key(|(_, label)| !label.to_lowercase().contains("yamaha"));
    let preferred = ports[0].0.clone();
    let mut last_err = String::new();
    for (hw, _label) in &ports {
        match send_via_rawmidi(hw, bytes) {
            Ok(()) => return Ok(format!("hw:{hw}")),
            Err(e) => last_err = e,
        }
    }
    match send_via_amidi(&preferred, bytes) {
        Ok(()) => Ok(format!("hw:{preferred}")),
        Err(e) => Err(format!("{last_err} ; amidi : {e}")),
    }
}

/// Correspondance port RawMIDI (`hw:N,0,0`) -> port ALSA sequencer
/// (`client:port`) portant les notes. L'appairage se fait sur le nom de
/// carte/clavier (ex. « Yamaha … » présent des deux côtés) ; `None` si aucun
/// port sequencer ne correspond, auquel cas les notes ne sont pas routées.
#[cfg(not(feature = "android-port"))]
pub fn seq_port_for_raw(hw: &str) -> Option<String> {
    let hw = hw.strip_prefix("raw:").unwrap_or(hw).strip_prefix("hw:").unwrap_or(hw);
    let label = list_rawmidi_ports().into_iter().find(|(h, _)| h == hw).map(|(_, l)| l)?;
    let base = label.split(" (hw:").next().unwrap_or(&label).trim().to_lowercase();
    let seq = alsa::seq::Seq::open(None, None, true).ok()?;
    let mut fallback: Option<String> = None;
    for client in alsa::seq::ClientIter::new(&seq) {
        let cid = client.get_client();
        if cid <= 14 { continue; } // System (0) et Midi Through (14) : pas du matériel.
        let cname = client.get_name().unwrap_or("?").trim().to_lowercase();
        for port in alsa::seq::PortIter::new(&seq, cid) {
            let caps = port.get_capability();
            if !(caps.contains(alsa::seq::PortCap::READ) && caps.contains(alsa::seq::PortCap::SUBS_READ)) { continue; }
            let candidate = format!("{}:{}", cid, port.get_port());
            if cname == base || base.contains(&cname) || cname.contains(&base) {
                return Some(candidate);
            }
            if fallback.is_none() && (cname.contains("yamaha") || base.contains("yamaha")) {
                fallback = Some(candidate);
            }
        }
    }
    fallback
}

#[cfg(not(feature = "android-port"))]
fn send_cc_via_seq(client: i32, port: i32, param: u8, value: u8) -> Result<(), String> {
    let seq = alsa::seq::Seq::open(None, None, true).map_err(|e| format!("Impossible d'ouvrir le séquenceur ALSA : {e}"))?;
    let _ = seq.set_client_name(c"qfluidsynth-mobile");
    let our_port = seq.create_simple_port(c"qfluidsynth-mobile out", alsa::seq::PortCap::READ | alsa::seq::PortCap::SUBS_READ, alsa::seq::PortType::MIDI_GENERIC).map_err(|e| format!("Impossible de créer le port de sortie : {e}"))?;
    let our_client = seq.client_id().map_err(|e| format!("Client ALSA inconnu : {e}"))?;
    let ps = alsa::seq::PortSubscribe::empty().map_err(|e| format!("Abonnement ALSA impossible : {e}"))?;
    ps.set_sender(alsa::seq::Addr { client: our_client, port: our_port });
    ps.set_dest(alsa::seq::Addr { client, port });
    seq.subscribe_port(&ps).map_err(|e| format!("Abonnement vers {client}:{port} refusé : {e}"))?;
    let mut ev = alsa::seq::Event::new(alsa::seq::EventType::Controller, &alsa::seq::EvCtrl { channel: 0, param: param as u32, value: value as i32 });
    ev.set_source(our_port);
    ev.set_dest(alsa::seq::Addr { client, port });
    ev.set_direct();
    let result = seq.event_output_direct(&mut ev).map(|_| ()).map_err(|e| format!("Échec de l'envoi MIDI vers {client}:{port} : {e}")).and_then(|_| seq.drain_output().map(|_| ()).map_err(|e| format!("Vidange de la file ALSA impossible : {e}")));
    let _ = seq.unsubscribe_port(alsa::seq::Addr { client: our_client, port: our_port }, alsa::seq::Addr { client, port });
    result
}

#[cfg(not(feature = "android-port"))]
pub fn describe_yamaha_port() -> String {
    let raws = list_rawmidi_ports();
    if raws.is_empty() { return "Yamaha non détecté (aucun port RawMIDI, amidi -l vide) — branchez le clavier USB puis Rafraîchir.".to_string(); }
    for (_hw, label) in &raws { if label.to_lowercase().contains("yamaha") { return format!("Yamaha détecté : {label} — CC122/local control via ce port."); } }
    format!("Ports RawMIDI détectés : {} — sélectionnez votre clavier dans la liste.", raws.iter().map(|(_, label)| label.as_str()).collect::<Vec<_>>().join(" ; "))
}

struct Player {
    fluid: Fluid,
    channel_bank: [u16; 16],
    channel_program: [u8; 16],
    /// Dernier programme réellement sélectionné par canal (`None` = à
    /// resélectionner, après un changement de SoundFont).
    selected_program: [Option<(u16, u8)>; 16],
    active_sfont: usize,
    gain: f32,
    fx: SynthFxOptions,
    sample_rate: u32,

    // Aperçu sonore
    playing_preview: bool,
    frames_left: Option<u64>,
    frames_to_tick: u32,
    note_frames_left: u32,
    active_key: Option<u8>,
    step: usize,

    /// Diagnostic : voix actives publiées toutes les quelques trames.
    stats: StreamStats,
    callbacks: u32,
}

impl Player {
    fn new(fluid: Fluid, sample_rate: u32, gain: f32, fx: SynthFxOptions) -> Self {
        let active = fluid.active;
        Self {
            fluid,
            channel_bank: [0; 16],
            channel_program: [0; 16],
            selected_program: [None; 16],
            active_sfont: active,
            gain,
            fx: fx.clamped(),
            sample_rate,
            playing_preview: false,
            frames_left: None,
            frames_to_tick: 0,
            note_frames_left: 0,
            active_key: None,
            step: 0,
            stats: StreamStats::default(),
            callbacks: 0,
        }
    }

    fn set_stats(&mut self, stats: StreamStats) {
        self.stats = stats;
    }

    fn tick_interval(&self) -> u32 {
        (self.sample_rate as f32 * TICK_SECONDS).round().max(1.0) as u32
    }
    fn note_interval(&self) -> u32 {
        (self.sample_rate as f32 * NOTE_SECONDS).round().max(1.0) as u32
    }

    /// Sélectionne le preset (banque, programme) du canal, sans refaire
    /// l'appel FluidSynth quand il est déjà en place : sans ce garde-fou,
    /// chaque note jouée relançait une recherche de preset dans le callback
    /// audio.
    fn select_program(&mut self, channel: u8, bank: u16, program: u8) {
        // Canal MIDI toujours ramené à 0..=15 : un canal hors plage venant
        // d'ALSA ou de la CLI ne doit pas indexer les tableaux par canal.
        let channel = channel & 0x0F;
        let channel_index = channel as usize;
        if self.selected_program[channel_index] == Some((bank, program)) {
            return;
        }
        let sfont = self.fluid.sfont_ids.get(self.active_sfont).copied().unwrap_or(-1);
        if sfont < 0 { return; }
        unsafe {
            fluid_synth_program_select(self.fluid.synth, channel as c_int, sfont, bank as c_int, program as c_int);
        }
        self.selected_program[channel_index] = Some((bank, program));
    }

    fn apply_gain(&self) {
        unsafe { fluid_synth_set_gain(self.fluid.synth, self.gain); }
    }

    fn apply_fx(&self, fx: &SynthFxOptions) {
        let fx = fx.clamped();
        let s = self.fluid.synth;
        unsafe {
            fluid_synth_reverb_on(s, -1, fx.reverb_on as c_int);
            fluid_synth_set_reverb_group_roomsize(s, -1, fx.reverb_room_size);
            fluid_synth_set_reverb_group_damp(s, -1, fx.reverb_damp);
            fluid_synth_set_reverb_group_width(s, -1, fx.reverb_width);
            fluid_synth_set_reverb_group_level(s, -1, fx.reverb_level);
            fluid_synth_chorus_on(s, -1, fx.chorus_on as c_int);
            fluid_synth_set_chorus_group_nr(s, -1, fx.chorus_nr);
            fluid_synth_set_chorus_group_level(s, -1, fx.chorus_level);
            fluid_synth_set_chorus_group_speed(s, -1, fx.chorus_speed);
            fluid_synth_set_chorus_group_depth(s, -1, fx.chorus_depth);
            fluid_synth_set_chorus_group_type(s, -1, fx.chorus_type);
            fluid_synth_set_polyphony(s, fx.polyphony);
        }
    }

    fn stop_preview(&mut self) {
        if let Some(key) = self.active_key.take() {
            unsafe { fluid_synth_noteoff(self.fluid.synth, 0, key as c_int); }
        }
        unsafe { fluid_synth_all_sounds_off(self.fluid.synth, 0); }
        self.apply_gain();
        self.playing_preview = false;
        self.frames_left = None;
        self.note_frames_left = 0;
        self.frames_to_tick = 0;
        self.step = 0;
    }

    fn start_preview(&mut self, bank: u16, program: u8, seconds: f32) {
        self.stop_preview();
        self.select_program(0, bank, program);
        self.apply_gain();
        self.playing_preview = true;
        self.step = 0;
        self.frames_to_tick = 0;
        self.frames_left = if seconds > 0.0 {
            Some((seconds * self.sample_rate as f32) as u64)
        } else {
            None
        };
    }

    fn apply(&mut self, command: AudioCommand) {
        match command {
            AudioCommand::StartPreview { bank, program, seconds } => self.start_preview(bank, program, seconds),
            AudioCommand::StopPreview => self.stop_preview(),
            AudioCommand::MidiNoteOn { channel, note, velocity } => {
                let channel = channel & 0x0F;
                if velocity == 0 {
                    unsafe { fluid_synth_noteoff(self.fluid.synth, channel as c_int, note as c_int); }
                } else {
                    let bank = self.channel_bank[channel as usize];
                    let program = self.channel_program[channel as usize];
                    self.select_program(channel, bank, program);
                    unsafe { fluid_synth_noteon(self.fluid.synth, channel as c_int, note as c_int, velocity as c_int); }
                }
            }
            AudioCommand::MidiNoteOff { channel, note } => {
                let channel = channel & 0x0F;
                unsafe { fluid_synth_noteoff(self.fluid.synth, channel as c_int, note as c_int); }
            }
            AudioCommand::MidiProgramChange { channel, bank, program } => {
                let channel = channel & 0x0F;
                self.channel_bank[channel as usize] = bank;
                self.channel_program[channel as usize] = program;
                self.select_program(channel, bank, program);
            }

            AudioCommand::MidiAllNotesOff => {
                for ch in 0..16u8 {
                    unsafe { fluid_synth_all_sounds_off(self.fluid.synth, ch as c_int); }
                }
            }
            AudioCommand::MidiControlChange { channel, param, value } => {
                let channel = channel & 0x0F;
                unsafe {
                    fluid_synth_cc(self.fluid.synth, channel as c_int, param as c_int, value as c_int);
                }
            }
            AudioCommand::SetActiveSoundfont(index) => {
                if index < self.fluid.sfont_ids.len() && self.fluid.sfont_ids[index] >= 0 {
                    self.active_sfont = index;
                    self.fluid.active = index;
                    // Nouveau SoundFont : les programmes doivent être
                    // resélectionnés sur le nouveau fichier.
                    self.selected_program = [None; 16];
                    for ch in 0..16u8 {
                        self.select_program(ch, self.channel_bank[ch as usize], self.channel_program[ch as usize]);
                    }
                }
            }
            AudioCommand::SetGain(gain) => {
                self.gain = gain.clamp(0.0, MAX_GAIN);
                self.apply_gain();
            }
            AudioCommand::SetFxOptions(fx) => {
                self.fx = fx.clamped();
                self.apply_fx(&self.fx);
            }
        }
    }

    fn note_off_if_due(&mut self, frames: u32) {
        if self.note_frames_left == 0 { return; }
        if frames >= self.note_frames_left {
            if let Some(key) = self.active_key.take() {
                unsafe { fluid_synth_noteoff(self.fluid.synth, 0, key as c_int); }
            }
            self.note_frames_left = 0;
        } else {
            self.note_frames_left -= frames;
        }
    }

    fn tick(&mut self) {
        if let Some(key) = self.active_key.take() {
            unsafe { fluid_synth_noteoff(self.fluid.synth, 0, key as c_int); }
        }
        let offset = PREVIEW_MOTIF[self.step % PREVIEW_MOTIF.len()];
        let key = (BASE_KEY as i16 + offset as i16).clamp(0, 127) as u8;
        unsafe { fluid_synth_noteon(self.fluid.synth, 0, key as c_int, NOTE_VELOCITY); }
        self.active_key = Some(key);
        self.note_frames_left = self.note_interval();
        self.step = self.step.wrapping_add(1);
    }

    fn advance(&mut self, frames: u32) {
        if !self.playing_preview { return; }
        if let Some(left) = self.frames_left {
            if left <= frames as u64 {
                self.stop_preview();
                return;
            }
            self.frames_left = Some(left - frames as u64);
        }
        self.note_off_if_due(frames);
        if self.frames_to_tick <= frames {
            self.frames_to_tick = self.tick_interval();
            self.tick();
        } else {
            self.frames_to_tick -= frames;
        }
    }

    fn render(&mut self, frames: usize, left: &mut [i16], right: &mut [i16]) -> bool {
        // Publie le nombre de voix actives sans jamais bloquer le callback.
        self.stats
            .frames
            .fetch_add(frames as u64, Ordering::Relaxed);
        self.callbacks = self.callbacks.wrapping_add(1);
        if self.callbacks.is_multiple_of(16) {
            let voices = unsafe { fluid_synth_get_active_voice_count(self.fluid.synth) }.max(0) as u32;
            self.stats.active_voices.store(voices, Ordering::Relaxed);
            self.stats.peak_voices.fetch_max(voices, Ordering::Relaxed);
        }
        // Le retour du rendu compte : fluid_synth_write_s16 renvoie 0 en
        // succès. Garder tel quel les tampons précédents (le callback
        // ramène alors du son périmé en boucle) masquerait la panne ; on
        // signale l'échec à l'appelant pour qu'il rende du silence.
        let written = unsafe {
            fluid_synth_write_s16(
                self.fluid.synth,
                frames as c_int,
                left.as_mut_ptr() as *mut c_void,
                0,
                1,
                right.as_mut_ptr() as *mut c_void,
                0,
                1,
            )
        };
        // fluid_synth_write_s16 renvoie 0 en succès, un code négatif en échec.
        written == 0
    }
}

/// Vrai si c'est l'application qui a posé `PIPEWIRE_LATENCY` (l'utilisateur
/// ne l'avait pas fixée) : dans ce cas elle est réajustée quand on change la
/// fréquence ou le tampon, sinon la valeur de l'utilisateur est respectée.
pub static PIPEWIRE_LATENCY_OWNS_ENV: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Met à jour `PIPEWIRE_LATENCY` d'après la configuration audio, si
/// l'application en est propriétaire.
#[cfg(not(feature = "android-port"))]
pub fn sync_pipewire_latency(config: AudioConfig) {
    if !PIPEWIRE_LATENCY_OWNS_ENV.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let config = config.clamped();
    std::env::set_var(
        "PIPEWIRE_LATENCY",
        format!("{}/{}", config.buffer_frames, config.sample_rate),
    );
}

/// Envoi de commandes vers le moteur audio, **stable** même quand le flux est
/// reconstruit : le thread MIDI en garde une copie. Sans cela, changer la
/// fréquence ou le tampon jetait la file de commandes et les notes suivantes
/// étaient poussées dans le vide jusqu'au redémarrage de l'application.
#[derive(Clone, Default)]
pub struct CommandSender {
    producer: Arc<Mutex<Option<HeapProd<AudioCommand>>>>,
}

impl CommandSender {
    pub fn push(&self, command: AudioCommand) {
        if let Ok(mut guard) = self.producer.lock() {
            if let Some(producer) = guard.as_mut() {
                let _ = producer.try_push(command);
            }
        }
    }

    /// Branché par le nouveau flux au moment où il démarre.
    fn install(&self, producer: HeapProd<AudioCommand>) {
        if let Ok(mut guard) = self.producer.lock() {
            *guard = Some(producer);
        }
    }

    /// Détache la file quand le flux se ferme : les commandes suivantes sont
    /// ignorées plutôt que d'accumuler pour un flux qui n'existe plus.
    pub fn detach(&self) {
        if let Ok(mut guard) = self.producer.lock() {
            *guard = None;
        }
    }
}

pub struct SynthAudio {
    _stream: Stream,
    pub commands: CommandSender,
    /// Configuration réellement obtenue (le pilote peut en imposer une
    /// autre).
    pub config: AudioConfig,
    /// `false` si le pilote a refusé un tampon fixe et qu'on a repris son
    /// tampon par défaut (latence non garantie).
    pub fixed_buffer: bool,
    /// Compteurs de diagnostic (underruns, voix actives).
    pub stats: StreamStats,
}

impl SynthAudio {
    // 8 paramètres : le moteur a besoin de la liste des SoundFonts, du
    // périphérique, du gain, des effets et des options bas niveau. Un
    // struct de paramètres toucherait tous les appels (bridge, CLI, tests)
    // pour un gain purement cosmétique : l'avertissement est assumé ici.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        soundfonts: &[String],
        active: usize,
        output_device: &str,
        gain: f32,
        fx: &SynthFxOptions,
        audio: AudioConfig,
        engine: EngineOptions,
        commands: CommandSender,
    ) -> Result<Self, String> {
        let requested = audio.clamped();
        let host = cpal::default_host();
        let device = if output_device.is_empty() {
            host.default_output_device().ok_or_else(|| "Aucun haut-parleur détecté".to_string())?
        } else {
            host.output_devices().map_err(|e| e.to_string())?
                .find(|d| d.name().map(|n| n == output_device).unwrap_or(false))
                .ok_or_else(|| format!("Sortie audio introuvable : {output_device}"))?
        };
        let supported = device.default_output_config().map_err(|e| format!("Configuration audio indisponible: {e}"))?;
        let sample_format = supported.sample_format();
        let mut config: StreamConfig = supported.into();

        // Fréquence demandée : on retient une plage de configuration qui
        // l'accepte réellement, sinon la plus proche proposée par le
        // périphérique (toutes les cartes n'acceptent pas 44,1 kHz).
        let mut chosen: Option<StreamConfig> = None;
        let mut exact: Option<StreamConfig> = None;
        let mut buffer_range: Option<(u32, u32)> = None;
        if let Ok(ranges) = device.supported_output_configs() {
            for range in ranges {
                if range.sample_format() != sample_format {
                    continue;
                }
                let (min_rate, max_rate) = (range.min_sample_rate().0, range.max_sample_rate().0);
                if max_rate == 0 {
                    continue;
                }
                // La plage de tampons doit être lue avant `with_sample_rate`,
                // qui consomme la plage.
                let range_buffer = match range.buffer_size() {
                    cpal::SupportedBufferSize::Range { min, max } => Some((*min, *max)),
                    cpal::SupportedBufferSize::Unknown => None,
                };
                let rate = requested.sample_rate.clamp(min_rate, max_rate);
                let candidate = range.with_sample_rate(cpal::SampleRate(rate)).config();
                if rate == requested.sample_rate {
                    exact = Some(candidate.clone());
                    buffer_range = range_buffer;
                    break;
                }
                if chosen.is_none() {
                    chosen = Some(candidate);
                }
            }
        }
        if let Some(exact) = exact {
            config = exact;
        } else if let Some(closest) = chosen {
            config = closest;
            if buffer_range.is_none() {
                buffer_range = Some((
                    crate::audio::MIN_BUFFER_FRAMES,
                    crate::audio::MAX_BUFFER_FRAMES,
                ));
            }
        }
        let sample_rate = config.sample_rate.0;
        config.channels = config.channels.max(1);
        let channels = config.channels as usize;

        // Tampon imposé : sans cela le pilote choisit souvent plusieurs
        // dizaines de millisecondes de tampon, d'où la latence ressentie.
        // Quand le périphérique publie sa plage, on impose la taille
        // demandée ; s'il ne dit rien, on le laisse choisir (imposer une
        // taille inconnue ferait échouer l'ouverture du flux).
        let (buffer_frames, fixed_buffer) = match buffer_range {
            Some((min, max)) => {
                let frames = requested.buffer_frames.clamp(min, max);
                config.buffer_size = cpal::BufferSize::Fixed(frames);
                (frames, true)
            }
            None => {
                config.buffer_size = cpal::BufferSize::Default;
                (requested.buffer_frames, false)
            }
        };

        if !matches!(sample_format, SampleFormat::F32 | SampleFormat::I16 | SampleFormat::U16) {
            return Err(format!("Format audio non supporté: {sample_format:?}"));
        }

        let fluid = create_fluid(soundfonts, active, sample_rate, fx, engine)?;
        let mut player = Player::new(fluid, sample_rate, gain, *fx);
        let stats = StreamStats::default();
        player.set_stats(stats.clone());
        let rb = HeapRb::<AudioCommand>::new(512);
        let (producer, mut consumer) = rb.split();

        // Applique dès l'ouverture le gain et les effets enregistrés
        // (create_fluid ne met que les valeurs des réglages `synth.*` ; le
        // type de chorus, sans réglage équivalent, n'y passe pas).
        player.apply_gain();
        player.apply_fx(fx);
        // Chaque erreur du callback correspond à un défaut de tampon
        // (underrun/xrun) : on la compte pour l'afficher dans l'interface.
        let underruns = Arc::clone(&stats.underruns);
        let fatal = Arc::clone(&stats.fatal);
        // Un périphérique en erreur rappelle ce gestionnaire en boucle : sans
        // temporisation, le journal défilait sans fin et le disque avec. Le
        // compteur, lui, reste exact (il alimente le diagnostic). Une rafale
        // (32 erreurs en une demi-seconde, comme un `POLLERR` d'ALSA qui ne
        // s'efface pas) signale un flux mort : on lève le drapeau pour que le
        // pont le relance, et on cesse d'imprimer — sans cela le pilote
        // rappelait ce gestionnaire des millions de fois.
        let mut last_report: Option<std::time::Instant> = None;
        let mut burst = 0u32;
        let mut burst_start: Option<std::time::Instant> = None;
        let err_fn = move |err: cpal::StreamError| {
            let total = underruns.fetch_add(1, Ordering::Relaxed) + 1;
            let now = std::time::Instant::now();
            // Fenêtre glissante réarmée : `burst_start` était lu via
            // `unwrap_or(now)` sans jamais être assigné la première fois,
            // donc non expiré, donc le compteur ne repartait jamais à 0.
            let expired = burst_start
                .map(|start| now.duration_since(start) > std::time::Duration::from_millis(500))
                .unwrap_or(true);
            if expired {
                burst_start = Some(now);
                burst = 0;
            }
            burst += 1;
            if burst >= 32 {
                if !fatal.swap(true, Ordering::Relaxed) {
                    eprintln!("Sortie audio en erreur : {err} — relance du flux en cours");
                }
                return;
            }
            let due = match last_report {
                Some(last) => now.duration_since(last) >= std::time::Duration::from_secs(2),
                None => true,
            };
            if due {
                last_report = Some(now);
                eprintln!("Erreur du flux audio de sortie ({total} au total) : {err}");
            }
        };

        macro_rules! build {
            ($sample:ty, $convert:expr) => {{
                let mut left: Vec<i16> = Vec::with_capacity(2048);
                let mut right: Vec<i16> = Vec::with_capacity(2048);
                device.build_output_stream(
                    &config,
                    move |data: &mut [$sample], _| {
                        // Drain commands
                        // Le consommateur est la seule extrémité utilisée ici.
                        while let Some(command) = consumer.try_pop() {
                            player.apply(command);
                        }
                        let frames = data.len() / channels;
                        // Tampons dimensionnés exactement à ce callback :
                        // ils ne grossissent jamais durablement (pas de
                        // `Vec` qui ne rétrécit jamais après un pic).
                        if left.len() != frames {
                            left.resize(frames, 0);
                            right.resize(frames, 0);
                        }
                        player.advance(frames as u32);
                        // En échec de rendu, silence plutôt que tampons périmés.
                        if !player.render(frames, &mut left, &mut right) {
                            left.fill(0);
                            right.fill(0);
                        }
                        for (index, frame) in data.chunks_exact_mut(channels).enumerate() {
                            // Conversion par canal : le mélange gauche+droite
                            // n'a rien à faire ici, sinon les deux canaux
                            // reçoivent la même moyenne (mono déguisé).
                            let lv = $convert(left[index]);
                            let rv = $convert(right[index]);
                            // Stéréo conservée sur les 2 premiers canaux,
                            // mono répété ensuite seulement si le
                            // périphérique a plus de 2 canaux (E19).
                            for (ch, slot) in frame.iter_mut().enumerate() {
                                *slot = match ch {
                                    0 => lv,
                                    1 => rv,
                                    _ => lv,
                                };
                            }
                        }
                    },
                    err_fn,
                    None,
                )
            }};
        }

        let stream = match sample_format {
            SampleFormat::F32 => build!(f32, |v: i16| v as f32 / i16::MAX as f32),
            SampleFormat::I16 => build!(i16, |v: i16| v),
            SampleFormat::U16 => build!(u16, |v: i16| (v as i32 + 32768) as u16),
            _ => unreachable!("format vérifié plus haut"),
        }
        .map_err(|e| format!("Impossible d'ouvrir la sortie audio: {e}"))?;

        stream.play().map_err(|e| format!("Impossible de démarrer la sortie audio: {e}"))?;
        // Le flux tourne : à partir de maintenant les commandes (thread MIDI,
        // curseurs) visent cette file, même si elles ont été envoyées avant.
        commands.install(producer);

        Ok(Self {
            _stream: stream,
            commands,
            config: AudioConfig {
                sample_rate,
                buffer_frames,
            },
            fixed_buffer,
            stats,
        })
    }

    /// Description lisible de la sortie réellement obtenue.
    pub fn describe(&self) -> String {
        let latency = self.config.latency_ms();
        if self.fixed_buffer {
            format!(
                "{} Hz, tampon {} échantillons ({latency:.1} ms)",
                self.config.sample_rate, self.config.buffer_frames
            )
        } else {
            format!(
                "{} Hz, tampon géré par le pilote ({} échantillons visés, {latency:.1} ms)",
                self.config.sample_rate, self.config.buffer_frames
            )
        }
    }

    pub fn start_preview(&self, bank: u16, program: u8, seconds: f32) {
        self.commands.push(AudioCommand::StartPreview { bank, program, seconds });
    }
    pub fn stop_preview(&self) {
        self.commands.push(AudioCommand::StopPreview);
    }
    pub fn midi_program_change(&self, channel: u8, bank: u16, program: u8) {
        self.commands.push(AudioCommand::MidiProgramChange { channel, bank, program });
    }
    pub fn midi_note_on(&self, channel: u8, note: u8, velocity: u8) {
        self.commands.push(AudioCommand::MidiNoteOn {
            channel,
            note,
            velocity,
        });
    }
    pub fn midi_note_off(&self, channel: u8, note: u8) {
        self.commands.push(AudioCommand::MidiNoteOff { channel, note });
    }
    pub fn midi_all_sounds_off(&self) {
        self.commands.push(AudioCommand::MidiAllNotesOff);
    }
    pub fn set_active_soundfont(&self, index: usize) {
        self.commands.push(AudioCommand::SetActiveSoundfont(index));
    }
    pub fn set_gain(&self, gain: f32) {
        self.commands.push(AudioCommand::SetGain(gain));
    }
    pub fn set_fx_options(&self, fx: SynthFxOptions) {
        self.commands.push(AudioCommand::SetFxOptions(fx));
    }

}

#[cfg(test)]
mod fx_tests {
    use super::*;

    /// Les tests qui initialisent un moteur audio doivent se succéder :
    /// deux initialisations simultanées du pilote (PortAudio/ALSA) font
    /// avorter le processus de test.
    static AUDIO_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn test_soundfont() -> Option<String> {
        crate::storage::DEFAULT_SOUNDFONTS
            .iter()
            .find(|path| Path::new(path).is_file())
            .map(|path| path.to_string())
    }

    /// Le CC122 doit réellement arriver au port visé, avec le bon numéro de
    /// contrôleur et la bonne valeur : un message malformé peut mettre un
    /// clavier dans un état muet.
    #[test]
    fn cc122_reaches_the_destination_port() {
        use alsa::seq::{EvCtrl, PortCap, PortType, Seq};

        let target = Seq::open(None, None, true).expect("séquenceur ALSA");
        let _ = target.set_client_name(c"qfs-cc-target");
        let port = target
            .create_simple_port(
                c"in",
                PortCap::WRITE | PortCap::SUBS_WRITE,
                PortType::MIDI_GENERIC,
            )
            .expect("port de destination");
        let client = target.client_id().expect("client de destination");

        let result = send_local_control(&format!("{client}:{port}"), true);
        eprintln!("envoi : {result:?}");
        assert!(result.is_ok(), "l'envoi doit réussir : {result:?}");

        std::thread::sleep(std::time::Duration::from_millis(120));
        // Un seul objet d'entrée ALSA à la fois : on le garde ouvert et on
        // vide la file entre chaque envoi.
        let mut input = target.input();
        let mut controllers: Vec<(u32, i32)> = Vec::new();
        let drain = |input: &mut alsa::seq::Input, controllers: &mut Vec<(u32, i32)>| {
            while input.event_input_pending(true).unwrap_or(0) > 0 {
                if let Ok(event) = input.event_input() {
                    if let Some(control) = event.get_data::<EvCtrl>() {
                        controllers.push((control.param, control.value));
                    }
                }
            }
        };
        drain(&mut input, &mut controllers);

        // La séquence de rétablissement doit aussi être valide : CC121 puis
        // CC123, pour sortir un clavier d'un état bloqué.
        send_control_change(&format!("{client}:{port}"), 121, 0).expect("CC121");
        send_control_change(&format!("{client}:{port}"), 123, 0).expect("CC123");
        std::thread::sleep(std::time::Duration::from_millis(120));
        drain(&mut input, &mut controllers);
        eprintln!("contrôleurs reçus : {controllers:?}");
        assert!(
            controllers.iter().any(|(param, value)| *param == 122 && *value == 0x7F),
            "le clavier doit recevoir CC122 = 127 (Local On), reçu : {controllers:?}"
        );
        assert!(
            controllers.contains(&(121, 0)) && controllers.contains(&(123, 0)),
            "réinitialisation attendue (CC121 et CC123), reçu : {controllers:?}"
        );
    }

    /// Envoyer le CC122 ne doit pas couper la route d'entrée : si
    /// l'abonnement établi pour les notes meurt au passage, le clavier
    /// devient muet sans raison.
    #[test]
    fn sending_cc122_keeps_our_input_route() {
        use alsa::seq::{Addr, EvNote, Event, EventType, PortCap, PortSubscribe, PortType, Seq};

        let keyboard = Seq::open(None, None, true).expect("séquenceur ALSA");
        let _ = keyboard.set_client_name(c"qfs-fake-keyboard");
        let k_port = keyboard
            .create_simple_port(
                c"out",
                PortCap::READ | PortCap::SUBS_READ | PortCap::WRITE | PortCap::SUBS_WRITE,
                PortType::MIDI_GENERIC,
            )
            .expect("port du clavier virtuel");
        let k_client = keyboard.client_id().expect("client du clavier virtuel");

        // Notre port d'entrée, tel que le crée le thread MIDI.
        let ours = Seq::open(None, None, true).expect("séquenceur ALSA");
        let _ = ours.set_client_name(c"qfs-fake-app");
        let in_port = ours
            .create_simple_port(
                c"in",
                PortCap::WRITE | PortCap::SUBS_WRITE,
                PortType::MIDI_GENERIC,
            )
            .expect("port d'entrée");
        let our_client = ours.client_id().expect("client de l'application");
        let subscribe = PortSubscribe::empty().expect("abonnement");
        subscribe.set_sender(Addr {
            client: k_client,
            port: k_port,
        });
        subscribe.set_dest(Addr {
            client: our_client,
            port: in_port,
        });
        ours.subscribe_port(&subscribe).expect("abonnement clavier -> app");

        let play_note = |key: u8| {
            let mut event = Event::new(
                EventType::Noteon,
                &EvNote {
                    channel: 0,
                    note: key,
                    velocity: 100,
                    ..EvNote::default()
                },
            );
            event.set_source(k_port);
            event.set_dest(Addr {
                client: our_client,
                port: in_port,
            });
            event.set_direct();
            keyboard.event_output_direct(&mut event).expect("envoi de la note");
            keyboard.drain_output().expect("vidange");
        };

        // Une note doit arriver avant l'envoi du CC122…
        play_note(60);
        std::thread::sleep(std::time::Duration::from_millis(120));
        let mut input = ours.input();
        let before = { input.event_input_pending(true).unwrap_or(0) > 0 && input.event_input().is_ok() };
        drop(input);
        assert!(before, "la note doit atteindre l'application");

        let started = std::time::Instant::now();
        let sent = send_local_control(&format!("{k_client}:{k_port}"), true);
        let elapsed = started.elapsed();
        eprintln!("CC122 : {sent:?} en {elapsed:?}");
        assert!(elapsed < std::time::Duration::from_secs(2), "l'envoi ne doit pas bloquer");

        // …et encore après.
        play_note(62);
        std::thread::sleep(std::time::Duration::from_millis(120));
        let mut input = ours.input();
        let after = { input.event_input_pending(true).unwrap_or(0) > 0 && input.event_input().is_ok() };
        drop(input);
        assert!(after, "la route clavier -> application doit survivre au CC122");
    }

    /// Brancher un clavier doit être vu sans bouton : on crée un port MIDI
    /// comme le ferait un périphérique et on attend l'annonce ALSA.
    #[test]
    fn device_watch_reports_a_new_midi_port() {
        use alsa::seq::{PortCap, PortType};
        use std::sync::atomic::AtomicBool;

        let changed = Arc::new(AtomicBool::new(false));
        let changed_for_thread = changed.clone();
        // Fil de surveillance : il vit jusqu'à la fin du processus (lecture
        // ALSA bloquante), on ne le rejoint donc pas.
        std::thread::spawn(move || watch_device_changes(changed_for_thread));
        // Laisse le temps de s'abonner à System:Announce.
        std::thread::sleep(std::time::Duration::from_millis(300));
        changed.store(false, Ordering::Relaxed);

        let seq = alsa::seq::Seq::open(None, None, true).expect("séquenceur ALSA disponible");
        let _ = seq.set_client_name(c"qfs-test-device");
        let _port = seq
            .create_simple_port(
                c"probe",
                PortCap::READ | PortCap::SUBS_READ,
                PortType::MIDI_GENERIC,
            )
            .expect("création du port de test");

        let mut seen = false;
        for _ in 0..40 {
            if changed.load(Ordering::Relaxed) {
                seen = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }

        assert!(seen, "un nouveau port MIDI doit être signalé à l'interface");
    }

    /// Un changement de réglage ferme le flux puis en ouvre un autre :
    /// l'ouverture suivante doit réussir sans redémarrer l'application.
    #[test]
    fn reopening_the_stream_after_drop_succeeds() {
        let _guard = AUDIO_TEST_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
        let Some(sf) = test_soundfont() else {
            eprintln!("aucun SoundFont de test, test ignoré");
            return;
        };
        let configs = [
            AudioConfig::default(),
            AudioConfig {
                sample_rate: 44_100,
                buffer_frames: 256,
            },
            AudioConfig::default(),
        ];
        let commands = CommandSender::default();
        for (round, config) in configs.into_iter().enumerate() {
            let audio = SynthAudio::new(
                std::slice::from_ref(&sf),
                0,
                "",
                DEFAULT_GAIN,
                &SynthFxOptions::default(),
                config,
                EngineOptions::default(),
                commands.clone(),
            );
            match audio {
                Ok(ref audio) => eprintln!("réouverture {round} : {}", audio.describe()),
                Err(err) => panic!("réouverture {round} impossible : {err}"),
            }
            commands.detach();
            drop(audio);
        }
    }

    /// Après un changement de réglage (flux reconstruit), les commandes
    /// envoyées par un canal créé *avant* la reconstruction doivent encore
    /// atteindre le nouveau moteur : c'est le cas du thread MIDI.
    #[test]
    fn commands_survive_a_stream_rebuild() {
        let _guard = AUDIO_TEST_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
        let Some(sf) = test_soundfont() else {
            eprintln!("aucun SoundFont de test, test ignoré");
            return;
        };
        let commands = CommandSender::default();
        let spawn = |config: AudioConfig| {
            SynthAudio::new(
                std::slice::from_ref(&sf),
                0,
                "",
                DEFAULT_GAIN,
                &SynthFxOptions::default(),
                config,
                EngineOptions::default(),
                commands.clone(),
            )
            .expect("sortie audio disponible pour le test")
        };

        let first = spawn(AudioConfig::default());
        // Simule rebuild_audio : file détachée, ancien flux jeté, nouveau flux.
        commands.detach();
        drop(first);
        let second = spawn(AudioConfig {
            sample_rate: 44_100,
            buffer_frames: 256,
        });

        // Le canal gardé par le thread MIDI est celui créé avant le rebuild.
        commands.push(AudioCommand::MidiNoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        });
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert!(
            second.stats.active_voices.load(Ordering::Relaxed) >= 1,
            "la note doit atteindre le moteur reconstruit, pas l'ancien"
        );
        drop(second);
    }

    /// Le nombre de voix actives doit être publié vers l'interface depuis le
    /// callback de rendu (source du diagnostic de charge).
    #[test]
    fn active_voice_count_is_published() {
        let _guard = AUDIO_TEST_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
        let Some(sf) = test_soundfont() else {
            eprintln!("aucun SoundFont de test, test ignoré");
            return;
        };
        let fx = SynthFxOptions::default();
        let fluid = create_fluid(&[sf], 0, 48_000, &fx, EngineOptions::default())
            .expect("création du moteur FluidSynth");
        let mut player = Player::new(fluid, 48_000, DEFAULT_GAIN, fx);
        let stats = StreamStats::default();
        player.set_stats(stats.clone());

        player.apply(AudioCommand::MidiNoteOn {
            channel: 0,
            note: 60,
            velocity: 100,
        });
        let mut left = vec![0i16; 128];
        let mut right = vec![0i16; 128];
        for _ in 0..20 {
            player.render(128, &mut left, &mut right);
        }

        assert!(
            stats.active_voices.load(Ordering::Relaxed) >= 1,
            "une note tenue doit compter au moins une voix active"
        );
        assert!(stats.peak_voices.load(Ordering::Relaxed) >= 1);
        assert_eq!(
            stats.frames.load(Ordering::Relaxed),
            20 * 128,
            "le compteur de trames doit refléter le rendu (chien de garde du flux)"
        );
        assert_eq!(stats.underruns.load(Ordering::Relaxed), 0, "aucun underrun sans erreur du pilote");
    }

    /// Le flux audio doit réellement prendre la fréquence et le tampon
    /// demandés (sans quoi l'option ne sert à rien). Ignoré si la machine
    /// n'a aucune sortie audio.
    #[test]
    fn requested_audio_config_reaches_the_stream() {
        let _guard = AUDIO_TEST_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
        let Some(sf) = test_soundfont() else {
            eprintln!("aucun SoundFont de test, test ignoré");
            return;
        };
        let requested = AudioConfig {
            sample_rate: 44_100,
            buffer_frames: 256,
        };
        match SynthAudio::new(
            &[sf],
            0,
            "",
            DEFAULT_GAIN,
            &SynthFxOptions::default(),
            requested,
            EngineOptions::default(),
            CommandSender::default(),
        ) {
            Ok(audio) => {
                eprintln!("sortie obtenue : {} (tampon fixe : {})", audio.describe(), audio.fixed_buffer);
                assert_eq!(audio.config.sample_rate, requested.sample_rate);
                assert_eq!(audio.config.buffer_frames, requested.buffer_frames);
            }
            Err(err) => eprintln!("aucune sortie audio disponible, test ignoré : {err}"),
        }
    }

    /// `PIPEWIRE_LATENCY` doit suivre les réglages quand c'est l'application
    /// qui l'a posée, et rester intacte quand l'utilisateur l'a définie.
    #[test]
    fn pipewire_latency_follows_our_config_only() {
        let _guard = AUDIO_TEST_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
        let config = AudioConfig {
            sample_rate: 44_100,
            buffer_frames: 256,
        };

        PIPEWIRE_LATENCY_OWNS_ENV.store(true, std::sync::atomic::Ordering::Relaxed);
        sync_pipewire_latency(config);
        assert_eq!(std::env::var("PIPEWIRE_LATENCY").unwrap(), "256/44100");

        // Valeur fournie par l'utilisateur : jamais écrasée.
        PIPEWIRE_LATENCY_OWNS_ENV.store(false, std::sync::atomic::Ordering::Relaxed);
        std::env::set_var("PIPEWIRE_LATENCY", "1024/48000");
        sync_pipewire_latency(AudioConfig::default());
        assert_eq!(std::env::var("PIPEWIRE_LATENCY").unwrap(), "1024/48000");
        std::env::remove_var("PIPEWIRE_LATENCY");
    }

    #[test]
    fn audio_config_clamps_and_reports_latency() {
        let out_of_range = AudioConfig {
            sample_rate: 1,
            buffer_frames: 1_000_000,
        }
        .clamped();
        assert_eq!(out_of_range.sample_rate, MIN_SAMPLE_RATE);
        assert_eq!(out_of_range.buffer_frames, MAX_BUFFER_FRAMES);

        // 128 trames à 48 kHz ≈ 2,7 ms, la latence visée par défaut.
        let default = AudioConfig::default();
        assert!((default.latency_ms() - 2.666).abs() < 0.01);
    }

    /// Les préréglages doivent rester dans les bornes FluidSynth, ne rien
    /// changer à la polyphonie, et proposer les trois cas attendus.
    #[test]
    fn presets_stay_within_fluid_ranges() {
        let by_name = |name: &str| {
            FX_PRESETS
                .iter()
                .find(|preset| preset.name == name)
                .unwrap_or_else(|| panic!("préréglage « {name} » absent"))
        };
        for preset in FX_PRESETS {
            assert!(!preset.name.is_empty());
            assert_eq!(
                preset.options,
                preset.options.clamped(),
                "préréglage « {} » hors bornes",
                preset.name
            );
        }

        let dry = by_name("Sec");
        assert!(!dry.options.reverb_on && !dry.options.chorus_on);

        let hall = by_name("Hall");
        assert!(hall.options.reverb_on);
        assert!(!hall.options.chorus_on);
        assert!(hall.options.reverb_room_size > dry.options.reverb_room_size);

        let chorus = by_name("Chorus large");
        assert!(chorus.options.chorus_on);
        assert!(!chorus.options.reverb_on);
        assert!(chorus.options.chorus_nr >= 5);
        assert!(chorus.options.chorus_level > SynthFxOptions::default().chorus_level);
    }

    /// Les options d'effets doivent réellement atteindre le moteur
    /// FluidSynth (réglages `synth.*` à la création, setters ensuite).
    #[test]
    fn fx_options_reach_the_fluidsynth_engine() {
        let _guard = AUDIO_TEST_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
        let Some(sf) = test_soundfont() else {
            eprintln!("aucun SoundFont de test, test ignoré");
            return;
        };
        let fx = SynthFxOptions {
            reverb_on: true,
            reverb_room_size: 0.7,
            chorus_on: true,
            chorus_nr: 7,
            chorus_type: 1,
            polyphony: 128,
            ..SynthFxOptions::default()
        };
        let fluid = create_fluid(&[sf], 0, 48_000, &fx, EngineOptions::default())
            .expect("création du moteur FluidSynth");
        let mut player = Player::new(fluid, 48_000, DEFAULT_GAIN, fx);
        unsafe {
            let s = player.fluid.synth;
            assert!((fluid_synth_get_reverb_roomsize(s) - 0.7).abs() < 1e-6);
            assert_eq!(fluid_synth_get_chorus_nr(s), 7);
            assert_eq!(fluid_synth_get_polyphony(s), 128);
        }

        // Modification à chaud : les setters temps réel (fx_group -1)
        // doivent aussi être pris en compte.
        player.apply(AudioCommand::SetFxOptions(SynthFxOptions {
            reverb_room_size: 0.25,
            chorus_nr: 2,
            chorus_type: 1,
            polyphony: 32,
            ..fx
        }));
        unsafe {
            let s = player.fluid.synth;
            assert!((fluid_synth_get_reverb_roomsize(s) - 0.25).abs() < 1e-6);
            assert_eq!(fluid_synth_get_chorus_nr(s), 2);
            assert_eq!(fluid_synth_get_chorus_type(s), 1);
            assert_eq!(fluid_synth_get_polyphony(s), 32);
        }
    }

    /// Les noms sf2 anciens sont en CP1252 : « Flûte 8' » ne doit pas
    /// s'afficher avec un caractère de remplacement.
    #[test]
    fn cp1252_preset_names_decode() {
        assert_eq!(decode_cp1252(b"Fl\xFBte 8'"), "Flûte 8'");
        assert_eq!(decode_cp1252(b"Principal 2'"), "Principal 2'");
        assert_eq!(decode_cp1252(&[0x93, b'a', 0x94]), "\u{201C}a\u{201D}");
    }

    /// E30 (SysEx) : un paquet Yamaha mal formé (mauvais préfixe, tronqué,
    /// sans F7, trop long) est rejeté ; un paquet bien formé ne prétend
    /// jamais un nombre de touches deviné.
    #[test]
    fn yamaha_inquiry_rejects_malformed_packets() {
        // Préfixe faux.
        assert!(super::parse_yamaha_inquiry(&[0xF0, 0x41, 0x10, 0x7D, 1, 2, 3, 4, 5, 6, 7, 0xF7]).is_none());
        // Tronqué.
        assert!(super::parse_yamaha_inquiry(&[0xF0, 0x43, 0x10]).is_none());
        assert!(super::parse_yamaha_inquiry(&[]).is_none());
        // Sans octet de fin F7.
        assert!(super::parse_yamaha_inquiry(&[0xF0, 0x43, 0x10, 0x7D, 1, 2, 3, 4, 5, 6, 7, 8]).is_none());
        // Trop long (> 512 octets) même avec le bon préfixe.
        let mut long = vec![0x41u8; 600];
        long[0] = 0xF0; long[1] = 0x43; long[2] = 0x10; long[3] = 0x7D; long[599] = 0xF7;
        assert!(super::parse_yamaha_inquiry(&long).is_none());
    }

    #[test]
    fn yamaha_inquiry_never_invents_a_key_count() {
        // Paquet bien formé contenant des octets qui ressembleraient à une
        // plage de touches (21..108) : ils ne doivent produire AUCUN
        // nombre de touches — le format n'est pas deviné.
        let mut pkt = vec![0xF0u8, 0x43, 0x10, 0x7D];
        pkt.extend_from_slice(b"DGX-670");
        pkt.push(21); pkt.push(108);
        pkt.push(0xF7);
        let info = super::parse_yamaha_inquiry(&pkt).expect("paquet valide");
        assert!(info.sysex_reply);
        assert!(info.keys_label.is_empty(), "touches inventées : {:?}", info.keys_label);
        assert!(info.model.contains("DGX-670"), "modèle lu : {:?}", info.model);
    }

    /// La liste ne contient que les presets banc 0 du fichier demandé :
    /// pour le SoundFont de test, les programmes sont triés, uniques et
    /// dans 0..=127 — aucun instrument d'un autre fichier ne s'y invite.
    #[test]
    fn presets_come_from_the_requested_soundfont_only() {
        let Some(sf) = test_soundfont() else { return };
        let _guard = AUDIO_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let presets = list_soundfont_presets(&sf);
        assert!(!presets.is_empty(), "le SoundFont de test doit avoir des presets");
        // Triés par (banque, programme), uniques, numéros MIDI sur 7 bits
        // et banques limitées à celles exposées dans l'interface.
        let keys: Vec<(u16, u8)> = presets.iter().map(|p| (p.bank, p.program)).collect();
        let mut sorted = keys.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(keys, sorted, "(banque, programme) triés et uniques");
        assert!(keys.iter().all(|(_, program)| *program <= 127));
        assert!(presets.iter().all(|p| EXPOSED_BANKS.contains(&p.bank)));
        assert!(presets.iter().all(|p| !p.name.trim().is_empty()));
    }

}

#[cfg(not(feature = "android-port"))]
pub fn send_local_control(port_id: &str, enabled: bool) -> Result<String, String> {
    let value: u8 = if enabled { 0x7F } else { 0x00 };
    send_control_change(port_id, 122, value)
}

/// Informations recueillies sur le clavier connecté, pour le popup « Info ».
/// Tous les champs texte sont déjà formatés en français, prêts à afficher.
/// `keys_label` est vide quand le nombre de touches n'a pas pu être
/// déterminé (ALSA ne le fournit pas et la réponse SysEx n'arrive pas).
#[derive(Debug, Clone, Default)]
pub struct KeyboardInfo {
    pub name: String,
    pub model: String,
    pub id_label: String,
    pub transport_label: String,
    pub keys_label: String,
    pub functions: Vec<String>,
    pub sysex_reply: bool,
    // Informations exposées par le périphérique USB (sysfs) : identité,
    // version, vitesse, bus et interfaces.
    pub usb_manufacturer: String,
    pub usb_product: String,
    pub usb_id: String,
    pub usb_serial: String,
    pub usb_version: String,
    pub usb_speed: String,
    pub usb_bus: String,
    pub usb_interfaces: String,
    // Informations exposées par le bus MIDI ALSA (carte, RawMIDI,
    // séquenceur et capacités du port).
    pub midi_card: String,
    pub midi_rawmidi: String,
    pub midi_seq_client: String,
    pub midi_seq_port: String,
}

#[cfg(not(feature = "android-port"))]
fn read_sysfs(path: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

#[cfg(not(feature = "android-port"))]
fn compact_name(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

#[cfg(not(feature = "android-port"))]
fn names_overlap(a: &str, b: &str) -> bool {
    a.len() >= 4 && b.len() >= 4 && (a.contains(b) || b.contains(a))
}

#[cfg(not(feature = "android-port"))]
fn parse_raw_card(port_id: &str) -> Option<u32> {
    let hw = port_id.strip_prefix("raw:").unwrap_or(port_id);
    let hw = hw.strip_prefix("hw:").unwrap_or(hw);
    hw.split(',').next()?.parse().ok()
}

#[cfg(not(feature = "android-port"))]
fn parse_seq_port(port_id: &str) -> Option<(i32, i32)> {
    let parts: Vec<&str> = port_id.split(':').collect();
    if parts.len() != 2 {
        return None;
    }
    Some((parts[0].parse().ok()?, parts[1].parse().ok()?))
}

#[cfg(not(feature = "android-port"))]
fn seq_client_name_for(port_id: &str) -> Option<String> {
    let (client_id, _) = parse_seq_port(port_id)?;
    let seq = alsa::seq::Seq::open(None, None, true).ok()?;
    let _ = seq.set_client_name(c"qfluidsynth-mobile info");
    for client in alsa::seq::ClientIter::new(&seq) {
        if client.get_client() == client_id {
            return client.get_name().ok().map(|s| s.to_string());
        }
    }
    None
}

/// Détaille un port du séquenceur ALSA : client, port et capacités.
#[cfg(not(feature = "android-port"))]
fn seq_port_details(port_id: &str) -> (String, String) {
    let Some((client_id, port_number)) = parse_seq_port(port_id) else {
        return (String::new(), String::new());
    };
    let Ok(seq) = alsa::seq::Seq::open(None, None, true) else {
        return (String::new(), String::new());
    };
    let _ = seq.set_client_name(c"qfluidsynth-mobile info");
    let mut client_name = String::new();
    for client in alsa::seq::ClientIter::new(&seq) {
        if client.get_client() == client_id {
            client_name = client.get_name().ok().map(|s| s.to_string()).unwrap_or_default();
            break;
        }
    }
    let mut port_name = String::new();
    let mut caps: Vec<&str> = Vec::new();
    for port in alsa::seq::PortIter::new(&seq, client_id) {
        if port.get_port() != port_number {
            continue;
        }
        port_name = port.get_name().ok().map(|s| s.to_string()).unwrap_or_default();
        let capability = port.get_capability();
        if capability.contains(alsa::seq::PortCap::READ) {
            caps.push("lecture");
        }
        if capability.contains(alsa::seq::PortCap::WRITE) {
            caps.push("écriture");
        }
        if capability.contains(alsa::seq::PortCap::SUBS_READ) {
            caps.push("abonnement lecture");
        }
        if capability.contains(alsa::seq::PortCap::SUBS_WRITE) {
            caps.push("abonnement écriture");
        }
        break;
    }
    let client = if client_name.is_empty() {
        format!("client {client_id}")
    } else {
        format!("client {client_id} — {client_name}")
    };
    let mut port = if port_name.is_empty() {
        format!("port {port_number}")
    } else {
        format!("port {port_number} — {port_name}")
    };
    if !caps.is_empty() {
        port = format!("{port} ({})", caps.join(", "));
    }
    (client, port)
}

#[cfg(not(feature = "android-port"))]
fn card_longname(card: u32) -> Option<String> {
    let ctl = alsa::ctl::Ctl::new(&format!("hw:{card}"), false).ok()?;
    let info = ctl.card_info().ok()?;
    info.get_longname()
        .or_else(|_| info.get_name())
        .ok()
        .map(|s| s.to_string())
}

/// Retrouve la carte ALSA associée à un port RawMIDI ou séquenceur, en
/// comparant son nom à celui du client ALSA (insensible à la casse et à la
/// ponctuation).
#[cfg(not(feature = "android-port"))]
fn card_index_for_port(port_id: &str, alias: &str) -> Option<u32> {
    if port_id.starts_with("raw:") {
        return parse_raw_card(port_id);
    }
    let client_name = seq_client_name_for(port_id).unwrap_or_default();
    let needle_client = compact_name(&client_name);
    let needle_alias = compact_name(alias);
    for card in 0..32u32 {
        let Some(longname) = card_longname(card) else {
            continue;
        };
        let hay = compact_name(&longname);
        if names_overlap(&hay, &needle_client) || names_overlap(&hay, &needle_alias) {
            return Some(card);
        }
    }
    None
}

/// Remonte du nœud ALSA d'une carte USB jusqu'au périphérique USB parent
/// dans sysfs (le dossier qui porte idVendor/idProduct).
#[cfg(not(feature = "android-port"))]
fn sysfs_usb_device_for_card(card: u32) -> Option<std::path::PathBuf> {
    let device = std::fs::canonicalize(format!("/sys/class/sound/card{card}/device")).ok()?;
    let mut current = Some(device.as_path());
    while let Some(path) = current {
        if path.join("idVendor").is_file() && path.join("idProduct").is_file() {
            return Some(path.to_path_buf());
        }
        current = path.parent();
    }
    None
}

#[cfg(not(feature = "android-port"))]
fn usb_device_by_name(alias: &str) -> Option<std::path::PathBuf> {
    let needle = compact_name(alias);
    if needle.len() < 4 {
        return None;
    }
    let mut devices: Vec<std::path::PathBuf> = std::fs::read_dir("/sys/bus/usb/devices")
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("idVendor").is_file() && path.join("idProduct").is_file())
        .collect();
    devices.sort();
    for device in devices {
        let manufacturer = read_sysfs(&device.join("manufacturer")).unwrap_or_default();
        let product = read_sysfs(&device.join("product")).unwrap_or_default();
        let hay = compact_name(&format!("{manufacturer} {product}"));
        if names_overlap(&hay, &needle) {
            return Some(device);
        }
    }
    None
}

#[cfg(not(feature = "android-port"))]
fn usb_speed_label(raw: &str) -> String {
    match raw {
        "1.5" => "1,5 Mbit/s (basse vitesse)".to_string(),
        "12" => "12 Mbit/s (pleine vitesse)".to_string(),
        "480" => "480 Mbit/s (haute vitesse)".to_string(),
        "5000" => "5 Gbit/s (SuperSpeed)".to_string(),
        "10000" => "10 Gbit/s (SuperSpeed+)".to_string(),
        _ => format!("{raw} Mbit/s"),
    }
}

#[cfg(not(feature = "android-port"))]
fn usb_class_label(class: &str, subclass: &str) -> String {
    let class = u8::from_str_radix(class.trim_start_matches("0x"), 16).unwrap_or(0);
    let subclass = u8::from_str_radix(subclass.trim_start_matches("0x"), 16).unwrap_or(0);
    match (class, subclass) {
        (1, 1) => "Audio (contrôle)".to_string(),
        (1, 2) => "Audio (flux)".to_string(),
        (1, 3) => "Audio (MIDI)".to_string(),
        (1, _) => "Audio".to_string(),
        (2, _) => "Communications (CDC)".to_string(),
        (3, _) => "HID".to_string(),
        (9, _) => "Hub".to_string(),
        (0xff, _) => "Propriétaire".to_string(),
        _ => format!("Classe USB 0x{class:02X}"),
    }
}

#[cfg(not(feature = "android-port"))]
fn usb_interfaces_summary(usb_device: &std::path::Path) -> String {
    let Some(name) = usb_device.file_name().and_then(|name| name.to_str()) else {
        return String::new();
    };
    let prefix = format!("{name}:");
    let mut labels: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/sys/bus/usb/devices") {
        for entry in entries.flatten() {
            let entry_name = entry.file_name().to_string_lossy().to_string();
            if !entry_name.starts_with(&prefix) {
                continue;
            }
            let path = entry.path();
            let class = read_sysfs(&path.join("bInterfaceClass")).unwrap_or_default();
            let subclass = read_sysfs(&path.join("bInterfaceSubClass")).unwrap_or_default();
            if class.is_empty() {
                continue;
            }
            let number = read_sysfs(&path.join("bInterfaceNumber")).unwrap_or_default();
            let number = u8::from_str_radix(number.trim_start_matches("0x"), 16)
                .map(|value| format!("if.{value} "))
                .unwrap_or_default();
            let label = format!("{number}{}", usb_class_label(&class, &subclass));
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
    }
    labels.sort();
    labels.join(", ")
}

#[cfg(not(feature = "android-port"))]
fn fill_usb_info(info: &mut KeyboardInfo, usb_device: &std::path::Path) {
    let vendor_id = read_sysfs(&usb_device.join("idVendor")).map(|v| v.to_ascii_uppercase());
    let product_id = read_sysfs(&usb_device.join("idProduct")).map(|v| v.to_ascii_uppercase());
    if let (Some(vendor_id), Some(product_id)) = (vendor_id, product_id) {
        info.usb_id = format!("{vendor_id}:{product_id}");
    }
    info.usb_manufacturer = read_sysfs(&usb_device.join("manufacturer")).unwrap_or_default();
    info.usb_product = read_sysfs(&usb_device.join("product")).unwrap_or_default();
    info.usb_serial = read_sysfs(&usb_device.join("serial")).unwrap_or_default();
    let spec = read_sysfs(&usb_device.join("version")).unwrap_or_default();
    let release = read_sysfs(&usb_device.join("bcdDevice"))
        .map(|raw| {
            u16::from_str_radix(raw.trim_start_matches("0x"), 16)
                .map(|value| format!("{}.{:02}", value >> 8, value & 0xFF))
                .unwrap_or(raw)
        })
        .unwrap_or_default();
    let mut version_parts: Vec<String> = Vec::new();
    if !spec.is_empty() {
        version_parts.push(format!("USB {spec}"));
    }
    if !release.is_empty() {
        version_parts.push(format!("révision {release}"));
    }
    info.usb_version = version_parts.join(", ");
    if let Some(speed) = read_sysfs(&usb_device.join("speed")) {
        info.usb_speed = usb_speed_label(&speed);
    }
    let bus = read_sysfs(&usb_device.join("busnum"));
    let devnum = read_sysfs(&usb_device.join("devnum"));
    let port = usb_device
        .file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.to_string());
    info.usb_bus = match (bus, devnum, port) {
        (Some(bus), Some(devnum), Some(port)) => {
            format!("bus {bus}, périphérique {devnum}, port {port}")
        }
        (Some(bus), Some(devnum), None) => format!("bus {bus}, périphérique {devnum}"),
        _ => String::new(),
    };
    info.usb_interfaces = usb_interfaces_summary(usb_device);
}

#[cfg(not(feature = "android-port"))]
fn fill_midi_bus_info(info: &mut KeyboardInfo, port_id: &str, card: Option<u32>) {
    if let Some(card) = card {
        if let Some(longname) = card_longname(card) {
            info.midi_card = format!("Carte ALSA {card} — {longname}");
        }
    }
    let raw_hw = if port_id.starts_with("raw:") {
        let hw = port_id.strip_prefix("raw:").unwrap_or(port_id);
        Some(hw.strip_prefix("hw:").unwrap_or(hw).to_string())
    } else {
        card.and_then(|card| {
            list_rawmidi_ports()
                .into_iter()
                .find(|(hw, _)| hw.starts_with(&format!("{card},")))
                .map(|(hw, _)| hw)
        })
    };
    if let Some(hw) = raw_hw {
        let mut parts = hw.split(',');
        let card_number = parts.next().unwrap_or("");
        let device_number = parts.next().unwrap_or("0");
        let path = format!("/dev/snd/midiC{card_number}D{device_number}");
        info.midi_rawmidi = if std::path::Path::new(&path).exists() {
            format!("hw:{hw} ({path})")
        } else {
            format!("hw:{hw}")
        };
    }
    let seq_id = if port_id.starts_with("raw:") {
        seq_port_for_raw(port_id)
    } else {
        Some(port_id.to_string())
    };
    if let Some(seq_id) = seq_id {
        let (client, port) = seq_port_details(&seq_id);
        info.midi_seq_client = client;
        info.midi_seq_port = port;
    }
}


/// Épluche une réponse Yamaha « Device Inquiry » (octets SysEx complets).
/// Format : F0 43 10 7D <device id> <response code> 00 4D … F7, où la
/// charge utile contient, en ASCII, le modèle (ex. « DGX-670 ») et l'id
/// de groupe. Le nombre de touches n'est PAS déduit d'octets ambigus (voir
/// plus bas) : il reste inconnu tant qu'aucun format vérifié ne le donne.
/// Renvoie `None` si le paquet n'est pas un manifeste Yamaha.
pub(crate) fn parse_yamaha_inquiry(data: &[u8]) -> Option<KeyboardInfo> {
    // Préfixe Yamaha complet F0 43 10 7D et longueur bornée (réponse
    // Device Inquiry courte) : tout paquet plus long ou mal formé est
    // rejeté plutôt que « deviné ».
    if data.len() < 12 || data.len() > 512 || data[0] != 0xF0 || data[1] != 0x43 || data[2] != 0x10 || data[3] != 0x7D {
        return None;
    }
    if *data.last()? != 0xF7 {
        return None;
    }
    // Charge utile ASCII : modèle et plages lisibles directement.
    let text: String = data.iter().map(|b| if b.is_ascii_graphic() || *b == b' ' { *b as char } else { ' ' }).collect();
    let mut model = String::new();
    for marker in ["DGX-", "PSR-", "YPG-", "P-", "MODX", "MONTAGE", "CP", "YS"] {
        if let Some(pos) = text.find(marker) {
            let rest = &text[pos..];
            let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == ' ')).unwrap_or(rest.len());
            let candidate = rest[..end].trim().to_string();
            if candidate.len() >= 3 {
                model = candidate;
                break;
            }
        }
    }
    // Nombre de touches : aucune supposition. L'ancienne heuristique
    // ("première paire d'octets plausible entre 21 et 108") inventait des
    // plages à partir d'octets sans rapport avec le clavier (en-têtes,
    // identifiants…). Sans format de réponse documenté et vérifié sur le
    // matériel, on laisse `keys_label` vide : l'interface affichera
    // « Non communiqué » plutôt qu'un chiffre fabriqué.
    let keys_label = String::new();
    Some(KeyboardInfo {
        model,
        keys_label,
        sysex_reply: true,
        ..KeyboardInfo::default()
    })
}

/// Interroge le clavier connecté pour le popup « Info ». ALSA ne donne ni le
/// nombre de touches ni les fonctions : on tente la réponse SysEx Yamaha
/// « Device Inquiry » (F0 43 10 7D … F7) via le port sequencer correspondant
/// au clavier, avec repli RawMIDI. Si rien ne répond, on retombe sur les
/// informations ALSA (nom de carte, identifiant, transport) et la liste des
/// fonctions réellement utilisées par l'application.
/// Requiert le port : appelé depuis le fil QML uniquement.
#[cfg(not(feature = "android-port"))]
pub fn keyboard_info(port_id: &str) -> KeyboardInfo {
    let mut info = KeyboardInfo::default();
    // Nom et identifiant depuis la sélection courante.
    let selected = list_midi_inputs().into_iter().find(|(id, _)| id == port_id);
    if let Some((id, label)) = &selected {
        info.name = label.clone();
        info.id_label = id.clone();
    } else if port_id.starts_with("raw:") {
        let hw = port_id.strip_prefix("raw:").unwrap_or(port_id);
        info.id_label = format!("hw:{hw}");
        if let Some((_, label)) = list_rawmidi_ports().into_iter().find(|(h, _)| format!("raw:{h}") == port_id || format!("hw:{h}") == format!("hw:{hw}")) {
            info.name = label;
        }
    } else {
        info.id_label = port_id.to_string();
    }
    if info.name.is_empty() {
        info.name = "Clavier MIDI".to_string();
    }
    // Informations matérielles exposées par USB (sysfs) et par le bus MIDI
    // ALSA : carte, RawMIDI, client/port séquenceur et capacités.
    let card = card_index_for_port(port_id, &info.name);
    let usb_device = card
        .and_then(sysfs_usb_device_for_card)
        .or_else(|| usb_device_by_name(&info.name));
    if let Some(usb_device) = &usb_device {
        fill_usb_info(&mut info, usb_device);
        info.transport_label = "USB (ALSA sequencer / RawMIDI)".to_string();
    }
    fill_midi_bus_info(&mut info, port_id, card);
    // Modèle déduit du nom ALSA quand il porte une référence Yamaha lisible.
    if info.transport_label.is_empty() && info.name.to_lowercase().contains("yamaha") {
        info.transport_label = "USB (ALSA sequencer / RawMIDI)".to_string();
    }
    // Réponse SysEx Yamaha : Device Inquiry vers le port sequencer du
    // clavier (les notes y sont déjà routées), écoute courte.
    let seq_id = if port_id.starts_with("raw:") {
        seq_port_for_raw(port_id)
    } else {
        Some(port_id.to_string())
    };
    if let Some(seq_id) = seq_id {
        if let Some(parsed) = query_yamaha_inquiry(&seq_id) {
            info.sysex_reply = true;
            if !parsed.model.is_empty() {
                info.model = parsed.model;
            }
            if !parsed.keys_label.is_empty() {
                info.keys_label = parsed.keys_label;
            }
        }
    }
    if info.model.is_empty() && info.name.to_lowercase().contains("yamaha") {
        // Le libellé ALSA contient souvent le modèle après « Yamaha ».
        if let Some(pos) = info.name.to_lowercase().find("yamaha") {
            let rest = info.name[pos + 6..].trim_start_matches([' ', '-', ':']);
            let model: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
            if !model.is_empty() {
                info.model = format!("Yamaha {model}");
            }
        }
    }
    if info.transport_label.is_empty() {
        info.transport_label = if port_id.starts_with("raw:") { "USB RawMIDI".to_string() } else { "ALSA sequencer".to_string() };
    }
    // Fonctions réellement exercées par l'application sur ce clavier.
    info.functions = vec![
        "Notes et vélocité (canaux 0\u{2013}15)".to_string(),
        "Changements de programme (canal 0 : banque choisie dans l'interface)".to_string(),
        "Pédale de sustain CC64 (notes soutenues tant qu'elle est enfoncée)".to_string(),
        "Local control CC122 On/Off (son direct du clavier)".to_string(),
        "Réinitialisation des contrôleurs CC121 et coupure totale CC123".to_string(),
        "Reprise après rebranchement USB (si « Reconnexion automatique » est activée)".to_string(),
    ];
    info
}

#[cfg(not(feature = "android-port"))]
fn query_yamaha_inquiry(seq_id: &str) -> Option<KeyboardInfo> {
    let parts: Vec<&str> = seq_id.split(':').collect();
    if parts.len() != 2 { return None; }
    let dst_client: i32 = parts[0].parse().ok()?;
    let dst_port: i32 = parts[1].parse().ok()?;
    let seq = alsa::seq::Seq::open(None, None, true).ok()?;
    let _ = seq.set_client_name(c"qfluidsynth-mobile info");
    let our_port = seq.create_simple_port(
        c"qfluidsynth-mobile inquiry",
        alsa::seq::PortCap::READ | alsa::seq::PortCap::SUBS_READ,
        alsa::seq::PortType::MIDI_GENERIC,
    ).ok()?;
    let our_client = seq.client_id().ok()?;
    let ps = alsa::seq::PortSubscribe::empty().ok()?;
    ps.set_sender(alsa::seq::Addr { client: dst_client, port: dst_port });
    ps.set_dest(alsa::seq::Addr { client: our_client, port: our_port });
    seq.subscribe_port(&ps).ok()?;
    // F0 43 10 7D 00 00 00 7D F7 : Device Inquiry Yamaha (réponse 7D).
    // Les SysEx passent par new_ext/get_ext dans alsa 0.9 (pas de EvSysex).
    let request: [u8; 9] = [0xF0, 0x43, 0x10, 0x7D, 0x00, 0x00, 0x00, 0x7D, 0xF7];
    let mut ev = alsa::seq::Event::new_ext(alsa::seq::EventType::Sysex, &request[..]);
    ev.set_source(our_port);
    ev.set_dest(alsa::seq::Addr { client: dst_client, port: dst_port });
    ev.set_direct();
    seq.event_output_direct(&mut ev).ok()?;
    seq.drain_output().ok()?;
    let mut input = seq.input();
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(700);
    while std::time::Instant::now() < deadline {
        match input.event_input_pending(true) {
            Ok(n) if n > 0 => {
                if let Ok(ev) = input.event_input() {
                    if ev.get_type() == alsa::seq::EventType::Sysex {
                        if let Some(bytes) = ev.get_ext() {
                            if let Some(parsed) = parse_yamaha_inquiry(bytes) {
                                let _ = seq.unsubscribe_port(alsa::seq::Addr { client: our_client, port: our_port }, alsa::seq::Addr { client: dst_client, port: dst_port });
                                return Some(parsed);
                            }
                        }
                    }
                }
            }
            _ => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    }
    let _ = seq.unsubscribe_port(alsa::seq::Addr { client: our_client, port: our_port }, alsa::seq::Addr { client: dst_client, port: dst_port });
    None
}

/// Envoie un changement de contrôleur (canal 0) au périphérique visé.
#[cfg(not(feature = "android-port"))]
pub fn send_control_change(port_id: &str, param: u8, value: u8) -> Result<String, String> {
    let bytes = [0xB0u8, param & 0x7F, value & 0x7F];
    let target = resolve_local_control_target(port_id)?;
    match target {
        LocalControlTarget::Seq { client, port, label } => {
            match send_cc_via_seq(client, port, param, value) {
                Ok(()) => Ok(format!("CC{param} = {value} envoyé à {label} (B0 {:02X} {:02X}) via abonnement ALSA", param, value)),
                Err(seq_err) => match raw_fallback_for_seq_client(client, &bytes) {
                    Ok(target_label) => Ok(format!("CC{param} = {value} envoyé à {target_label} (B0 {:02X} {:02X}) via RawMIDI ({seq_err})", param, value)),
                    Err(raw_err) => Err(format!("CC{param} non envoyé à {label} : {seq_err} ; repli RawMIDI : {raw_err}")),
                },
            }
        }
        LocalControlTarget::Raw { hw, label } => match send_via_rawmidi(&hw, &bytes) {
            Ok(()) => Ok(format!("CC{param} = {value} envoyé à {label} (B0 {:02X} {:02X}) via RawMIDI", param, value)),
            Err(raw_err) => match send_via_amidi(&hw, &bytes) {
                Ok(()) => Ok(format!("CC{param} = {value} envoyé à {label} (B0 {:02X} {:02X}) via amidi ({raw_err})", param, value)),
                Err(amidi_err) => Err(format!("CC{param} non envoyé à {label} : {raw_err} ; amidi : {amidi_err}")),
            },
        },
    }
}


// --- Variantes Android (feature `android-port`) ---------------------------
// L'implémentation vit dans `android.rs` (JNI vers android.media.midi) ; ces
// fonctions gardent exactement les mêmes signatures que celles d'ALSA pour
// que le pont QML ne connaisse pas la plateforme.

#[cfg(feature = "android-port")]
pub use crate::android::{
    describe_yamaha_port, keyboard_info, list_midi_inputs, list_rawmidi_ports,
    resolve_local_control_target, send_control_change, send_local_control,
    seq_port_for_raw, watch_device_changes,
};

/// Aucun bruit ALSA à filtrer sur Android (pas de libasound).
#[cfg(feature = "android-port")]
pub fn filter_alsa_noise() {}

/// PipeWire n'existe pas sur Android : aucun réglage d'environnement.
#[cfg(feature = "android-port")]
pub fn sync_pipewire_latency(_config: AudioConfig) {}
