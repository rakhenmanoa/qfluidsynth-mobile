#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, status_text)]
        #[qproperty(i32, status_seq)]
        #[qproperty(bool, sustain)]
        #[qproperty(i32, pedal_value)]
        #[qproperty(QString, soundfont_path)]
        #[qproperty(bool, soundfont_ok)]
        #[qproperty(QString, instruments_json)]
        #[qproperty(i32, bank)]
        #[qproperty(i32, program)]
        #[qproperty(QString, output_device)]
        #[qproperty(f32, gain)]
        #[qproperty(bool, local_control)]
        #[qproperty(bool, auto_reconnect)]
        #[qproperty(i32, active_soundfont)]
        #[qproperty(QString, midi_input)]
        #[qproperty(bool, midi_connected)]
        #[qproperty(QString, keyboard_info_json)]
        #[qproperty(QString, output_devices_json)]
        #[qproperty(QString, midi_inputs_json)]
        #[qproperty(QString, soundfonts_json)]
        #[qproperty(bool, reverb_on)]
        #[qproperty(f32, reverb_room_size)]
        #[qproperty(f32, reverb_damp)]
        #[qproperty(f32, reverb_level)]
        #[qproperty(f32, reverb_width)]
        #[qproperty(bool, chorus_on)]
        #[qproperty(i32, chorus_nr)]
        #[qproperty(f32, chorus_level)]
        #[qproperty(f32, chorus_speed)]
        #[qproperty(f32, chorus_depth)]
        #[qproperty(i32, chorus_type)]
        #[qproperty(i32, polyphony)]
        #[qproperty(QString, fx_presets_json)]
        #[qproperty(i32, sample_rate)]
        #[qproperty(i32, buffer_frames)]
        #[qproperty(i32, interp_method)]
        #[qproperty(i32, cpu_cores)]
        #[qproperty(QString, custom_presets_json)]
        #[qproperty(i32, underruns)]
        #[qproperty(i32, active_voices)]
        #[qproperty(i32, peak_voices)]
        #[qproperty(QString, notes_json)]
        type MidiController = super::MidiControllerRust;

        #[qinvokable]
        fn start(self: Pin<&mut MidiController>);

        #[qinvokable]
        fn set_soundfont(self: Pin<&mut MidiController>, path: &QString);

        #[qinvokable]
        fn choose_program(self: Pin<&mut MidiController>, bank: i32, program: i32);

        #[qinvokable]
        fn play_preview(self: Pin<&mut MidiController>);

        #[qinvokable]
        fn stop_preview(self: Pin<&mut MidiController>);

        #[qinvokable]
        fn apply_output_device(self: Pin<&mut MidiController>, name: &QString);

        #[qinvokable]
        fn apply_gain_value(self: Pin<&mut MidiController>, gain: f32);

        // Pas de #[qinvokable] : QML n'appelle que set_soundfont, qui
        // délègue à add_soundfont en interne. Exposer les deux dupliquerait
        // l'API sans aucun appelant QML.
        fn add_soundfont(self: Pin<&mut MidiController>, path: &QString);

        #[qinvokable]
        fn remove_soundfont(self: Pin<&mut MidiController>, index: i32);

        #[qinvokable]
        fn apply_active_soundfont(self: Pin<&mut MidiController>, index: i32);

        #[qinvokable]
        fn apply_midi_input(self: Pin<&mut MidiController>, id: &QString);

        #[qinvokable]
        fn disconnect_midi(self: Pin<&mut MidiController>);

        #[qinvokable]
        fn request_keyboard_info(self: Pin<&mut MidiController>);

        #[qinvokable]
        fn refresh_devices(self: Pin<&mut MidiController>);

        #[qinvokable]
        fn apply_local_control(self: Pin<&mut MidiController>, enabled: bool);

        #[qinvokable]
        fn apply_auto_reconnect(self: Pin<&mut MidiController>, enabled: bool);

        #[qinvokable]
        fn apply_fx_options(self: Pin<&mut MidiController>);

        #[qinvokable]
        fn apply_fx_preset(self: Pin<&mut MidiController>, index: i32);

        #[qinvokable]
        fn flush_settings(self: Pin<&mut MidiController>);

        #[qinvokable]
        fn apply_sample_rate(self: Pin<&mut MidiController>, hz: i32);

        #[qinvokable]
        fn apply_buffer_frames(self: Pin<&mut MidiController>, frames: i32);

        #[qinvokable]
        fn apply_interp_method(self: Pin<&mut MidiController>, method: i32);

        #[qinvokable]
        fn apply_cpu_cores(self: Pin<&mut MidiController>, cores: i32);

        #[qinvokable]
        fn save_custom_preset(self: Pin<&mut MidiController>, name: &QString);

        #[qinvokable]
        fn apply_custom_preset(self: Pin<&mut MidiController>, index: i32);

        #[qinvokable]
        fn delete_custom_preset(self: Pin<&mut MidiController>, index: i32);

        #[qinvokable]
        fn refresh_audio_stats(self: Pin<&mut MidiController>);

        #[qinvokable]
        fn poll_device_changes(self: Pin<&mut MidiController>);

        #[qinvokable]
        fn restore_keyboard(self: Pin<&mut MidiController>);

        #[qinvokable]
        fn refresh_notes(self: Pin<&mut MidiController>);

        #[qinvokable]
        fn play_note(self: Pin<&mut MidiController>, note: i32, velocity: i32);

        #[qinvokable]
        fn release_note(self: Pin<&mut MidiController>, note: i32);

    }

    impl cxx_qt::Threading for MidiController {}
}

use crate::audio::{
    SynthAudio, SynthFxOptions, list_midi_inputs, list_output_devices,
};
use crate::storage::Settings;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;

/// Instruments General MIDI de repli pour l'affichage CLI uniquement :
/// l'interface ne doit lister QUE les presets du SoundFont actif
/// (`list_soundfont_presets`), jamais cette liste fixe, qui prétendrait
/// que des instruments absents du fichier sont disponibles.
#[deprecated(note = "affichage CLI uniquement ; l'interface liste les presets du SoundFont actif")]
pub const INSTRUMENTS: &[(&str, u8)] = &[
    ("Piano acoustique", 0),
    ("Piano électrique", 4),
    ("Célesta", 9),
    ("Vibraphone", 11),
    ("Marimba", 12),
    ("Xylophone", 14),
    ("Cloches tubulaires", 15),
    ("Trompette", 56),
    ("Flûte", 73),
    ("Lead carré", 80),
    ("Lead scie", 81),
    ("Steel Drum", 114),
    ("Cymbale inversée", 119),
];

/// Notes tenues, partagées entre le fil MIDI et l'interface : un bit par
/// touche, sans verrou, pour ne jamais ralentir la lecture des évènements.
/// La pédale de sustain (CC 64) garde aussi allumées les notes relâchées
/// tant qu'elle est enfoncée.
#[derive(Default)]
pub(crate) struct NoteState {
    low: AtomicU64,
    high: AtomicU64,
    sus_low: AtomicU64,
    sus_high: AtomicU64,
    pedal: AtomicBool,
    pedal_value: AtomicU8,
}

impl NoteState {
    /// Découpe une touche en (mot de bits, masque) : 0–63 puis 64–127.
    pub(crate) fn slot(&self, note: u8) -> (&AtomicU64, u64) {
        let note = note.min(127);
        if note < 64 {
            (&self.low, 1u64 << note)
        } else {
            (&self.high, 1u64 << (note - 64))
        }
    }

    pub(crate) fn sus_slot(&self, note: u8) -> (&AtomicU64, u64) {
        let note = note.min(127);
        if note < 64 {
            (&self.sus_low, 1u64 << note)
        } else {
            (&self.sus_high, 1u64 << (note - 64))
        }
    }

    pub(crate) fn press(&self, note: u8) {
        let (word, mask) = self.slot(note);
        word.fetch_or(mask, Ordering::Relaxed);
    }

    pub(crate) fn release(&self, note: u8) {
        let (word, mask) = self.slot(note);
        if self.pedal.load(Ordering::Relaxed) {
            // La note reste sonore : on la déplace dans l'ensemble soutenu.
            word.fetch_and(!mask, Ordering::Relaxed);
            let (sus_word, sus_mask) = self.sus_slot(note);
            sus_word.fetch_or(sus_mask, Ordering::Relaxed);
        } else {
            word.fetch_and(!mask, Ordering::Relaxed);
            let (sus_word, sus_mask) = self.sus_slot(note);
            sus_word.fetch_and(!sus_mask, Ordering::Relaxed);
        }
    }

    pub(crate) fn set_pedal(&self, value: u8) {
        let on = value >= 64;
        self.pedal.store(on, Ordering::Relaxed);
        self.pedal_value.store(value, Ordering::Relaxed);
        if !on {
            // Pédale relâchée : les notes tenues par elle s'éteignent.
            self.sus_low.store(0, Ordering::Relaxed);
            self.sus_high.store(0, Ordering::Relaxed);
        }
    }

    pub(crate) fn sustain(&self) -> bool {
        self.pedal.load(Ordering::Relaxed)
    }

    pub(crate) fn pedal_value(&self) -> u8 {
        self.pedal_value.load(Ordering::Relaxed)
    }

    pub(crate) fn clear(&self) {
        self.low.store(0, Ordering::Relaxed);
        self.high.store(0, Ordering::Relaxed);
        self.sus_low.store(0, Ordering::Relaxed);
        self.sus_high.store(0, Ordering::Relaxed);
        self.pedal.store(false, Ordering::Relaxed);
        self.pedal_value.store(0, Ordering::Relaxed);
    }

    /// Touches « sonores » avant un effacement complet (disconnect, changement
    /// d'entrée) : chassées du visuel, elles doivent aussi être passées au
    /// moteur en note-off, sinon elles continuent de sonner. La pédale retenue
    /// ne compte pas : AllNotesOff/AllSoundsOff les coupe dans tous les cas.
    fn held_notes(&self) -> Vec<u8> {
        self.notes()
    }

    fn notes(&self) -> Vec<u8> {
        let low = self.low.load(Ordering::Relaxed);
        let high = self.high.load(Ordering::Relaxed);
        let sus_low = self.sus_low.load(Ordering::Relaxed);
        let sus_high = self.sus_high.load(Ordering::Relaxed);
        (0u8..128)
            .filter(|note| {
                let bit = if *note < 64 {
                    (low >> note) | (sus_low >> note)
                } else {
                    (high >> (note - 64)) | (sus_high >> (note - 64))
                };
                bit & 1 == 1
            })
            .collect()
    }
}

/// Préréglages d'effets exposés à l'interface (nom + description).
fn fx_presets_json() -> String {
    let values: Vec<serde_json::Value> = crate::audio::FX_PRESETS
        .iter()
        .map(|preset| serde_json::json!({ "name": preset.name, "description": preset.description }))
        .collect();
    serde_json::to_string(&values).unwrap_or_else(|_| "[]".to_string())
}

fn custom_presets_json(presets: &[crate::storage::CustomPreset]) -> String {
    let values: Vec<serde_json::Value> = presets
        .iter()
        .map(|preset| serde_json::json!({ "name": preset.name }))
        .collect();
    serde_json::to_string(&values).unwrap_or_else(|_| "[]".to_string())
}

/// Construit la liste des presets depuis le SoundFont actif : aucun repli
/// sur une liste General MIDI fixe. Chaque entrée porte sa banque sf2
/// (0, 9 ou 128) et son programme ; un SoundFont absent donne une liste
/// vide plutôt qu'une liste que le moteur ne peut pas jouer.
fn instruments_json_for(path: &str) -> String {
    let presets = crate::audio::list_soundfont_presets(path);
    instruments_json(&presets)
}

fn instruments_json(presets: &[crate::audio::Sf2Preset]) -> String {
    let values: Vec<serde_json::Value> = presets
        .iter()
        .map(|preset| {
            serde_json::json!({
                "name": preset.name,
                "bank": preset.bank,
                "program": preset.program,
            })
        })
        .collect();
    serde_json::to_string(&values).unwrap_or_else(|_| "[]".to_string())
}

/// Chemin du SoundFont actif, dérivé de l'index actif et non du champ
/// `soundfont` enregistré : les deux peuvent diverger si la configuration
/// a été retouchée à la main, et c'est l'index qui pilote le moteur.
fn active_soundfont_path(settings: &crate::storage::Settings) -> String {
    settings
        .soundfonts
        .get(settings.active_soundfont)
        .cloned()
        .unwrap_or_else(|| settings.soundfont.clone())
}

/// Ramène le couple (banque, programme) enregistré sur un preset
/// réellement présent dans la liste fournie : celui-ci a pu être choisi
/// avec un autre SoundFont (ex. programme 20 banque 0, absent de « Green
/// Positive »). Ordre de repli : le couple exact, sinon le premier preset
/// de la banque demandée, sinon ceux des banques 0, 9 puis 128 dans cet
/// ordre, sinon le premier preset du fichier.
fn clamp_preset_to_presets(
    bank: u16,
    program: u8,
    presets: &[crate::audio::Sf2Preset],
) -> (u16, u8) {
    if presets.iter().any(|p| p.bank == bank && p.program == program) {
        return (bank, program);
    }
    if let Some(preset) = presets.iter().find(|p| p.bank == bank) {
        return (preset.bank, preset.program);
    }
    for fallback in [0u16, 9, 128] {
        if let Some(preset) = presets.iter().find(|p| p.bank == fallback) {
            return (preset.bank, preset.program);
        }
    }
    presets
        .first()
        .map(|p| (p.bank, p.program))
        .unwrap_or((bank, program))
}

/// Décode une URL `file://` venant d'un sélecteur de fichiers Qt.
fn clean_path(raw: &str) -> String {
    let trimmed = raw.trim();
    // URI SAF Android : les segments sont percent-encodés (`%3A`, `%2F`…) et
    // doivent le rester, sinon ContentResolver ne retrouve plus le document
    // (« accès au fichier refusé »). On la transmet telle quelle.
    if trimmed.starts_with("content://") {
        return trimmed.to_string();
    }
    let text = trimmed.strip_prefix("file://").unwrap_or(trimmed);
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok();
            if let Some(value) = hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub struct MidiControllerRust {
    status_text: QString,
    /// Compte des messages affichés : il change même quand le texte est
    /// identique au précédent, ce que `status_text` ne fait pas.
    status_seq: i32,
    soundfont_path: QString,
    soundfont_ok: bool,
    instruments_json: QString,
    bank: i32,
    program: i32,
    output_device: QString,
    gain: f32,
    local_control: bool,
    auto_reconnect: bool,
    active_soundfont: i32,
    midi_input: QString,
    /// Vrai tant que le fil de lecture MIDI tourne : pilote le grisement
    /// des boutons Connecter / Déconnecter et du Local control. Distinct
    /// de `midi_input`, qui reste le clavier sélectionné même déconnecté.
    midi_connected: bool,
    /// Fiche du clavier connecté pour le popup « Info » (JSON sérialisé).
    keyboard_info_json: QString,
    output_devices_json: QString,
    midi_inputs_json: QString,
    soundfonts_json: QString,
    reverb_on: bool,
    reverb_room_size: f32,
    reverb_damp: f32,
    reverb_level: f32,
    reverb_width: f32,
    chorus_on: bool,
    chorus_nr: i32,
    chorus_level: f32,
    chorus_speed: f32,
    chorus_depth: f32,
    chorus_type: i32,
    polyphony: i32,
    fx_presets_json: QString,
    sample_rate: i32,
    buffer_frames: i32,
    interp_method: i32,
    cpu_cores: i32,
    custom_presets_json: QString,
    underruns: i32,
    active_voices: i32,
    sustain: bool,
    pedal_value: i32,
    peak_voices: i32,
    notes_json: QString,

    settings: Settings,
    audio: Option<SynthAudio>,
    /// File de commandes indépendante du flux : elle survit aux changements
    /// de fréquence, de tampon ou de moteur.
    commands: crate::audio::CommandSender,
    midi_stop: Option<Arc<AtomicBool>>,
    midi_thread: Option<std::thread::JoinHandle<()>>,
    /// Déconnexion demandée par l'utilisateur : tant qu'elle dure, le
    /// rebranchement automatique ne rallume pas l'entrée.
    user_disconnected: bool,
    started: Arc<AtomicBool>,
    /// Levé par l'observateur du séquenceur ALSA au branchement/débranchement
    /// d'un périphérique MIDI.
    devices_changed: Arc<AtomicBool>,
    /// Dernière liste d'entrées MIDI connue : les annonces ALSA concernent
    /// aussi nos propres clients transitoires, on ne rafraîchit donc que si
    /// la liste a réellement changé (sinon boucle sans fin).
    last_midi_inputs: Vec<(String, String)>,
    /// Surveillance du flux : nombre de trames vu au dernier contrôle et
    /// nombre de contrôles consécutifs sans progrès.
    last_frames: u64,
    stalled_polls: u32,
    /// Dernière relance du flux et délai avant la suivante : un périphérique
    /// durablement en panne ne doit pas être rouvert en boucle.
    last_rebuild: Option<std::time::Instant>,
    rebuild_backoff_ms: u64,
    /// Touches actuellement enfoncées sur le clavier, lues par le clavier
    /// visuel de l'interface.
    notes: Arc<NoteState>,
    /// Banque courante du canal 0 (0, 9 ou 128), lue par le fil MIDI
    /// d'entrée quand le clavier physique envoie un changement de
    /// programme : la banque choisie dans l'interface est conservée pour
    /// que les kits batterie restent jouables.
    current_bank: Arc<AtomicU16>,
    /// Dernière liste publiée : l'interface n'est réécrite que sur changement.
    last_notes: Vec<u8>,
    /// Cache de la dernière énumération de presets (chemin + presets) :
    /// `list_soundfont_presets` crée un moteur FluidSynth complet, il ne
    /// doit pas être relancé à chaque appel sur le fil Qt (E22).
    presets_cache: Option<(String, Vec<crate::audio::Sf2Preset>)>,
}

impl Default for MidiControllerRust {
    fn default() -> Self {
        let mut config = crate::storage::load();
        // Le SoundFont actif est celui pointé par l'index, pas le champ
        // `soundfont` copié à côté : les deux peuvent diverger dans un
        // fichier retouché à la main, et c'est l'index qui pilote le moteur.
        let active_path = active_soundfont_path(&config.settings);
        config.settings.soundfont = active_path.clone();
        let presets = crate::audio::list_soundfont_presets(&active_path);
        let (bank, program) = clamp_preset_to_presets(
            config.settings.bank,
            config.settings.program,
            &presets,
        );
        config.settings.bank = bank;
        config.settings.program = program;
        let current_bank = bank;
        let soundfont_ok = crate::storage::validate_soundfont(&active_path).is_ok();
        let status = if soundfont_ok {
            "Prêt — choisissez votre clavier MIDI USB dans Entrée MIDI.".to_string()
        } else {
            "SoundFont introuvable : choisissez un fichier .sf2 dans SoundFonts.".to_string()
        };

        Self {
            status_text: QString::from(&status),
            status_seq: 0,
            soundfont_path: QString::from(&config.settings.soundfont),
            soundfont_ok,
            instruments_json: QString::from(&instruments_json_for(&config.settings.soundfont)),
            bank: config.settings.bank as i32,
            program: config.settings.program as i32,
            output_device: QString::from(&config.settings.output_device),
            gain: config.settings.gain,
            local_control: config.settings.local_control,
            auto_reconnect: config.settings.auto_reconnect,
            active_soundfont: i32::try_from(config.settings.active_soundfont).unwrap_or(i32::MAX),
            midi_input: QString::from(&config.settings.midi_input),
            midi_connected: false,
            keyboard_info_json: QString::from(""),
            output_devices_json: QString::from("[]"),
            midi_inputs_json: QString::from("[]"),
            soundfonts_json: QString::from(&serde_json::to_string(&config.settings.soundfonts).unwrap_or_else(|_| "[]".to_string())),
            reverb_on: config.settings.fx.reverb_on,
            reverb_room_size: config.settings.fx.reverb_room_size as f32,
            reverb_damp: config.settings.fx.reverb_damp as f32,
            reverb_level: config.settings.fx.reverb_level as f32,
            reverb_width: config.settings.fx.reverb_width as f32,
            chorus_on: config.settings.fx.chorus_on,
            chorus_nr: config.settings.fx.chorus_nr,
            chorus_level: config.settings.fx.chorus_level as f32,
            chorus_speed: config.settings.fx.chorus_speed as f32,
            chorus_depth: config.settings.fx.chorus_depth as f32,
            chorus_type: config.settings.fx.chorus_type,
            polyphony: config.settings.fx.polyphony,
            fx_presets_json: QString::from(&fx_presets_json()),
            sample_rate: config.settings.sample_rate as i32,
            buffer_frames: config.settings.buffer_frames as i32,
            interp_method: config.settings.interp_method,
            cpu_cores: config.settings.cpu_cores,
            custom_presets_json: QString::from(&custom_presets_json(&config.settings.custom_presets)),
            underruns: 0,
            active_voices: 0,
            sustain: false,
            pedal_value: 0,
            peak_voices: 0,
            notes_json: QString::from("[]"),
            settings: config.settings,
            audio: None,
            commands: crate::audio::CommandSender::default(),
            midi_stop: None,
            midi_thread: None,
            user_disconnected: false,
            started: Arc::new(AtomicBool::new(false)),
            devices_changed: Arc::new(AtomicBool::new(false)),
            last_midi_inputs: Vec::new(),
            last_frames: 0,
            stalled_polls: 0,
            last_rebuild: None,
            rebuild_backoff_ms: 0,
            notes: Arc::new(NoteState::default()),
            current_bank: Arc::new(AtomicU16::new(current_bank)),
            last_notes: Vec::new(),
            presets_cache: Some((active_path.clone(), presets)),
        }
    }
}

// --- Helpers de nettoyage d'audit (n° 1 à 30) ---

/// Arrête le fil de lecture MIDI sans le joindre : la boucle de lecture fait
/// un `poll` court (20 ms), le fil voit le drapeau rapidement, mais un `join`
/// sur le thread d'interface resterait sans recours si ALSA se bloquait un
/// instant ; on supprime donc le handle et on laisse le fil mourir seul.
/// La commande AllSoundsOff est poussée AVANT, pendant que la file est validée.
fn silence_notes(notes: &Arc<NoteState>, audio: &Option<SynthAudio>, commands: &crate::audio::CommandSender) {
    let held = notes.held_notes();
    if held.is_empty() {
        notes.clear();
        return;
    }
    if let Some(audio) = audio {
        audio.midi_all_sounds_off();
    } else {
        // Pas de moteur (flux fermé) : la file n'a pas de consommateur, mais
        // elle survit à la reconstruction ; au prochain démarrage le moteur
        // applique ses commandes en attente. On pousse quand même.
        commands.push(crate::audio::AudioCommand::MidiAllNotesOff);
    }
    notes.clear();
}

/// Borne un index i32 en usize : les index négatifs deviennent impossibles
/// à convertir au lieu de tourner en géants (négatif |u32::MAX…).
fn idx_from_i32(index: i32) -> Option<usize> {
    usize::try_from(index).ok()
}

/// Borne un index usize vers i32 pour les propriétés QML.
fn i32_from_usize(index: usize) -> i32 {
    i32::try_from(index).unwrap_or(i32::MAX)
}

/// Gain issu de l'interface : un NaN envoyé par QML corromprait la config
/// (sérialisé en null, il casse le rechargement). On retombe sur le défaut.
fn sanitized_gain(gain: f32) -> Option<f32> {
    if gain.is_finite() && gain >= 0.0 {
        Some(gain.clamp(0.0, crate::audio::MAX_GAIN))
    } else {
        None
    }
}


/// Lance le fil de lecture MIDI pour l'entrée `id`. Linux : abonnement au
/// port du séquenceur ALSA. Android : sessions `android.media.midi`
/// (implémentation dans `android.rs`). Renvoie `None` si l'entrée n'a pas
/// pu être ouverte.
#[cfg(not(feature = "android-port"))]
fn spawn_midi_reader(
    id_for_thread: String,
    stop: Arc<AtomicBool>,
    producer: crate::audio::CommandSender,
    held: Arc<NoteState>,
    held_bank: Arc<AtomicU16>,
) -> Option<std::thread::JoinHandle<()>> {
    use crate::audio::AudioCommand;
    let stop_clone = Arc::clone(&stop);
    let handle = std::thread::spawn(move || {
            let mut id = id_for_thread;
            // Un id "raw:N,0,0" ne porte que le CC122 : on route les
            // notes via le port sequencer correspondant, si trouvé.
            if id.starts_with("raw:") {
                match crate::audio::seq_port_for_raw(&id) {
                    Some(seq_id) => id = seq_id,
                    None => return, // pas d'équivalent sequencer : pas de notes
                }
            }
            let seq = match alsa::seq::Seq::open(None, None, true) {
                Ok(s) => s,
                Err(_) => return,
            };
            let _ = seq.set_client_name(c"qfluidsynth-mobile");
            let our_port = match seq.create_simple_port(
                c"qfluidsynth-mobile in",
                alsa::seq::PortCap::WRITE | alsa::seq::PortCap::SUBS_WRITE,
                alsa::seq::PortType::MIDI_GENERIC,
            ) {
                Ok(p) => p,
                Err(_) => return,
            };
            // Parse "client:port" sequencer (déjà résolu depuis raw: ci-dessus).
            if id.starts_with("raw:") { return; }
            let parts: Vec<&str> = id.split(':').collect();
            if parts.len() != 2 { return; }
            let src_client: i32 = parts[0].parse().unwrap_or(-1);
            let src_port: i32 = parts[1].parse().unwrap_or(-1);
            if src_client < 0 || src_port < 0 { return; }

            let ps = match alsa::seq::PortSubscribe::empty() {
                Ok(p) => p,
                Err(_) => return,
            };
            ps.set_sender(alsa::seq::Addr { client: src_client, port: src_port });
            let our_client = seq.client_id().unwrap_or(-1);
            ps.set_dest(alsa::seq::Addr { client: our_client, port: our_port });
            let _ = seq.subscribe_port(&ps);

            let mut input = seq.input();
            // Descripteurs ALSA (crate alsa 0.9.1) : le récepteur est
            // `(&seq, Some(Direction::Capture))` implantant
            // `alsa::poll::Descriptors`, dont `get()` donne les `pollfd`.
            use alsa::poll::Descriptors as _;
            let mut poll_fds: Vec<libc::pollfd> =
                (&seq, Some(alsa::Direction::Capture)).get().unwrap_or_default();
            while !stop_clone.load(Ordering::Relaxed) {
                // Poll court (20 ms) : le drapeau d'arrêt est relu
                // souvent ; event_input_pending(true) pouvait dormir
                // indéfiniment si le clavier n'envoyait rien.
                if poll_fds.is_empty() {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    continue;
                }
                if alsa::poll::poll(&mut poll_fds, 20).is_err() {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    continue;
                }
                if !poll_fds.iter().any(|fd| fd.revents & libc::POLLIN != 0) {
                    continue;
                }
                // Drain complet : on épuise le tampon avant de repoll.
                loop {
                    if stop_clone.load(Ordering::Relaxed) { break; }
                    // fetch_sequencer = true : avec false, ALSA ne
                    // lit que son tampon local (vide), n'aspire rien
                    // du séquenceur et la boucle ne traite aucun
                    // évènement tout en tournant à vide.
                    match input.event_input_pending(true) {
                        Ok(n) if n > 0 => {}
                        _ => break,
                    }
                    let ev = match input.event_input() {
                        Ok(ev) => ev,
                        Err(_) => break,
                    };
                    use alsa::seq::{EvCtrl, EvNote};
                    match ev.get_type() {
                        alsa::seq::EventType::Noteon => {
                            if let Some(n) = ev.get_data::<EvNote>() {
                                if n.velocity == 0 {
                                    held.release(n.note);
                                    producer.push(AudioCommand::MidiNoteOff { channel: n.channel, note: n.note });
                                } else {
                                    held.press(n.note);
                                    producer.push(AudioCommand::MidiNoteOn { channel: n.channel, note: n.note, velocity: n.velocity });
                                }
                            }
                        }
                        alsa::seq::EventType::Noteoff => {
                            if let Some(n) = ev.get_data::<EvNote>() {
                                held.release(n.note);
                                producer.push(AudioCommand::MidiNoteOff { channel: n.channel, note: n.note });
                            }
                        }
                        alsa::seq::EventType::Pgmchange => {
                            if let Some(c) = ev.get_data::<EvCtrl>() {
                                // Le clavier physique change le programme du canal ;
                                // la banque reste celle choisie dans l'interface
                                // (le Yamaha n'envoie pas de CC0/CC32 utile ici).
                                let bank = if c.channel == 0 {
                                    held_bank.load(Ordering::Relaxed)
                                } else {
                                    0
                                };
                                producer.push(AudioCommand::MidiProgramChange { channel: c.channel, bank, program: c.value as u8 });
                            }
                        }
                        alsa::seq::EventType::Controller => {
                            if let Some(c) = ev.get_data::<EvCtrl>() {
                                if c.param == 64 {
                                    // Pédale de sustain : on garde les notes allumées
                                    // côté visuel, et FluidSynth gère la tenue audio.
                                    held.set_pedal(c.value as u8);
                                    producer.push(AudioCommand::MidiControlChange {
                                        channel: c.channel,
                                        param: 64,
                                        value: c.value as u8,
                                    });
                                } else if c.param == 120 || c.param == 123 {
                                    held.clear();
                                    producer.push(AudioCommand::MidiAllNotesOff);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
    });
    Some(handle)
}

#[cfg(feature = "android-port")]
fn spawn_midi_reader(
    id_for_thread: String,
    stop: Arc<AtomicBool>,
    producer: crate::audio::CommandSender,
    held: Arc<NoteState>,
    held_bank: Arc<AtomicU16>,
) -> Option<std::thread::JoinHandle<()>> {
    crate::android::spawn_midi_reader(id_for_thread, stop, producer, held, held_bank)
}

impl MidiControllerRust {
    /// Arrête le fil de lecture MIDI (arrêt non bloquant : aucun join).
    fn stop_midi_thread(&mut self) {
        if let Some(stop) = self.midi_stop.take() {
            stop.store(true, Ordering::SeqCst);
        }
        // Le handle est jeté sans join : le fil s'arrête à son prochain poll
        // (20 ms). Drop d'un JoinHandle détache le fil, il ne l'attend pas.
        self.midi_thread.take();
    }

    /// Extinction des notes sonores tenues (visuel + moteur).
    fn silence_held_notes(&self) {
        silence_notes(&self.notes, &self.audio, &self.commands);
    }

    /// Crée le moteur audio seulement s'il n'existe pas encore.
    /// Reconstruire à chaque appel rechargeait tous les SoundFonts et
    /// coupait la sortie à chaque aperçu ou sélection de clavier.
    /// Les appelants qui ont réellement besoin d'un moteur neuf mettent
    /// d'abord `self.audio = None`.
    /// Ferme le flux courant puis en ouvre un neuf, en réessayant : le
    /// pilote peut mettre un court instant à libérer le périphérique, et sans
    /// nouvelle tentative l'application restait muette jusqu'au redémarrage.
    fn rebuild_engine(&mut self) -> Result<(), String> {
        // La file est détachée avant la fermeture : plus aucune commande ne
        // vise le moteur qui va disparaître.
        self.commands.detach();
        self.audio = None;
        let mut last_err = String::new();
        for attempt in 0..3 {
            match self.ensure_audio() {
                Ok(()) => return Ok(()),
                Err(err) => {
                    last_err = err;
                    if attempt < 2 {
                        std::thread::sleep(std::time::Duration::from_millis(150));
                    }
                }
            }
        }
        Err(last_err)
    }

    fn ensure_audio(&mut self) -> Result<(), String> {
        if self.audio.is_some() {
            return Ok(());
        }
        let audio = SynthAudio::new(
            &self.settings.soundfonts,
            self.settings.active_soundfont,
            &self.settings.output_device,
            self.settings.gain,
            &self.settings.fx,
            crate::audio::AudioConfig {
                sample_rate: self.settings.sample_rate,
                buffer_frames: self.settings.buffer_frames,
            },
            crate::audio::EngineOptions {
                interp_method: self.settings.interp_method,
                cpu_cores: self.settings.cpu_cores,
            },
            self.commands.clone(),
        )?;
        self.audio = Some(audio);
        Ok(())
    }
}

impl qobject::MidiController {
    /// Affiche un message d'état et signale sa nouveauté à l'interface, même
    /// quand le texte est identique au précédent : la barre doit réapparaître
    /// et son compte à rebours repartir (deux « Aperçu arrêté » de suite, par
    /// exemple). `status_text` seul ne change pas dans ce cas, donc n'émet pas
    /// de notification.
    fn set_status(mut self: Pin<&mut Self>, message: QString) {
        self.as_mut().set_status_text(message);
        let seq = self.rust().status_seq.wrapping_add(1);
        self.as_mut().set_status_seq(seq);
    }

    pub fn start(mut self: Pin<&mut Self>) {
        if self.rust().started.swap(true, Ordering::SeqCst) {
            return;
        }

        // Un fil surveille les annonces ALSA : brancher ou débrancher un
        // clavier se voit sans passer par « Rafraîchir ».
        let changed = Arc::clone(&self.rust().devices_changed);
        std::thread::spawn(move || crate::audio::watch_device_changes(changed));

        self.as_mut().refresh_devices();
        let midi_id = self.rust().settings.midi_input.clone();
        // Aucune connexion automatique au démarrage : le clavier mémorisé
        // reste seulement sélectionné dans la liste, l'utilisateur doit
        // cliquer sur « Connecter » (ou activer la reconnexion automatique
        // pour les rebranchements en cours de session).
        if self.rust().soundfont_ok {
            if midi_id.is_empty() {
                self.as_mut().set_status(QString::from(&crate::audio::describe_yamaha_port()));
            } else {
                self.as_mut().set_status(QString::from(
                    "Clavier sélectionné — cliquez sur Connecter pour l'utiliser.",
                ));
            }
            // Prépare le moteur audio pour le clavier visuel : sans cela,
            // rien ne l'ouvrait tant qu'aucun clavier MIDI n'était branché
            // et les touches à l'écran restaient muettes. Ouverture unique
            // ici (cpal::Stream n'est pas Send, impossible de le construire
            // sur un fil d'arrière-plan puis de l'installer).
            if let Err(err) = self.as_mut().rust_mut().ensure_audio() {
                self.as_mut().set_soundfont_ok(false);
                self.as_mut().set_status(QString::from(&err));
            }
        }
        // La liste d'instruments est réémise pour que l'interface se mette
        // à jour maintenant que l'audio est disponible.
        self.as_mut().refresh_instruments_for_active();
    }

    /// Réémet la liste d'instruments pour le SoundFont actif et ramène le
    /// programme courant sur un preset réellement présent dans ce fichier.
    /// Appelé à chaque changement de SoundFont actif (défaut, `start`,
    /// ajout, retrait, sélection) pour que la liste ne contienne que les
    /// instruments du fichier actif.
    fn refresh_instruments_for_active(mut self: Pin<&mut Self>) {
        let path = active_soundfont_path(&self.rust().settings);
        // Cache : même SoundFont actif qu'à la dernière énumération, on
        // réémet sans relancer le moteur complet (coûteux sur le fil Qt).
        if let Some((cached_path, presets)) = self.rust().presets_cache.clone() {
            if cached_path == path {
                self.as_mut().apply_presets(presets);
                return;
            }
        }
        // Sinon : énumération sur un fil d'arrière-plan (elle crée un
        // moteur FluidSynth entier), puis publication via la file Qt.
        use cxx_qt::Threading as _;
        let qt_thread = self.qt_thread();
        let path_for_queue = path.clone();
        std::thread::spawn(move || {
            let presets = crate::audio::list_soundfont_presets(&path);
            let _ = qt_thread.queue(move |mut q| {
                // Ignore un résultat devenu périmé si le SoundFont actif a
                // changé pendant l'énumération (sinon sa liste écraserait
                // celle du SoundFont choisi entre-temps).
                let still_active =
                    active_soundfont_path(&q.as_mut().rust().settings) == path_for_queue;
                if !still_active {
                    return;
                }
                q.as_mut().rust_mut().presets_cache =
                    Some((path_for_queue.clone(), presets.clone()));
                q.as_mut().apply_presets(presets);
                // Le preset a pu être ramené dans les bornes du nouveau
                // SoundFont : on persiste la valeur corrigée.
                q.as_mut().persist();
            });
        });
    }

    /// Applique une liste de presets déjà énumérée (cache ou arrière-plan) :
    /// borne le couple courant sur un preset réel et publie la liste.
    fn apply_presets(mut self: Pin<&mut Self>, presets: Vec<crate::audio::Sf2Preset>) {
        let (bank, program) = clamp_preset_to_presets(
            self.rust().settings.bank,
            self.rust().settings.program,
            &presets,
        );
        self.as_mut().rust_mut().settings.bank = bank;
        self.as_mut().rust_mut().settings.program = program;
        self.as_mut().rust().current_bank.store(bank, Ordering::Relaxed);
        self.as_mut().set_bank(bank as i32);
        self.as_mut().set_program(program as i32);
        if let Some(audio) = self.as_mut().rust_mut().audio.as_ref() {
            audio.midi_program_change(0, bank, program);
        }
        self.as_mut()
            .set_instruments_json(QString::from(&instruments_json(&presets)));
    }


    pub fn set_soundfont(mut self: Pin<&mut Self>, path: &QString) {
        self.as_mut().add_soundfont(path);
    }

    /// Choisit un preset (banque, programme) du canal 0 : le menu
    /// « Instrument » (banque 0), « Rythmes » (banque 9) ou « Batterie /
    /// effets sonores » (banque 128) passe ce couple, et la banque est
    /// persistée avec le programme.
    pub fn choose_program(mut self: Pin<&mut Self>, bank: i32, program: i32) {
        let bank = bank.clamp(0, 255) as u16;
        let program = program.clamp(0, 127) as u8;
        self.as_mut().rust_mut().settings.bank = bank;
        self.as_mut().rust_mut().settings.program = program;
        self.as_mut().rust().current_bank.store(bank, Ordering::Relaxed);
        self.as_mut().set_bank(bank as i32);
        self.as_mut().set_program(program as i32);
        if let Some(audio) = self.as_mut().rust_mut().audio.as_ref() {
            audio.midi_program_change(0, bank, program);
        }
        self.as_mut().persist();
    }

    pub fn play_preview(mut self: Pin<&mut Self>) {
        let bank = self.rust().settings.bank;
        let program = self.rust().settings.program;
        match self.as_mut().rust_mut().ensure_audio() {
            Ok(()) => {
                if let Some(audio) = self.as_mut().rust_mut().audio.as_mut() {
                    // Réapplique le preset courant sur le canal 0.
                    audio.midi_program_change(0, bank, program);
                    audio.start_preview(bank, program, 4.0);
                }
                self.as_mut().set_soundfont_ok(true);
                self.as_mut().set_status(QString::from(
                    "Aperçu sonore (4 secondes)…",
                ));
            }
            Err(err) => {
                self.as_mut().set_soundfont_ok(false);
                self.as_mut().set_status(QString::from(&err));
            }
        }
    }

    pub fn stop_preview(mut self: Pin<&mut Self>) {
        if let Some(audio) = self.as_mut().rust_mut().audio.as_mut() {
            audio.stop_preview();
        }
        self.as_mut()
            .set_status(QString::from("Aperçu arrêté."));
    }

    /// Note enfoncée depuis le clavier visuel : elle emprunte le même chemin
    /// que le clavier physique (canal 0 du moteur) et s'allume aussitôt,
    /// même si la sortie audio doit d'abord être ouverte.
    pub fn play_note(mut self: Pin<&mut Self>, note: i32, velocity: i32) {
        let note = note.clamp(0, 127) as u8;
        let velocity = velocity.clamp(1, 127) as u8;
        // Le moteur est ouvert au démarrage (ou par un réglage) : jamais
        // d'ouverture de périphérique bloquante sur un appui de touche.
        if let Some(audio) = self.rust().audio.as_ref() {
            audio.midi_note_on(0, note, velocity);
        }
        self.as_mut().rust().notes.press(note);
        self.as_mut().refresh_notes();
    }

    /// Note relâchée depuis le clavier visuel : la touche s'éteint même si le
    /// moteur audio a été reconstruit entre-temps.
    pub fn release_note(mut self: Pin<&mut Self>, note: i32) {
        let note = note.clamp(0, 127) as u8;
        self.as_mut().rust().notes.release(note);
        if let Some(audio) = self.as_mut().rust_mut().audio.as_ref() {
            audio.midi_note_off(0, note);
        }
        self.as_mut().refresh_notes();
    }

    pub fn apply_output_device(mut self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        self.as_mut().rust_mut().settings.output_device = name.clone();
        self.as_mut().set_output_device(QString::from(&name));
        if let Err(err) = self.as_mut().rust_mut().rebuild_engine() {
            self.as_mut().set_soundfont_ok(false);
            self.as_mut().set_status(QString::from(&format!("Sortie audio « {name} » en échec : {err}")));
            return;
        }
        self.as_mut().persist();
        self.as_mut().refresh_devices();
    }

    pub fn apply_gain_value(mut self: Pin<&mut Self>, gain: f32) {
        let gain = match sanitized_gain(gain) {
            Some(g) => g,
            None => {
                // NaN/inf/négatif depuis QML : jamais jusqu'à FluidSynth ni
                // dans la config (JSON le rendrait null et casserait le
                // rechargement). On retombe sur le réglage persisté.
                let fallback = self.rust().settings.gain;
                self.as_mut().set_gain(fallback);
                return;
            }
        };
        self.as_mut().rust_mut().settings.gain = gain;
        self.as_mut().set_gain(gain);
        if let Some(audio) = self.as_mut().rust_mut().audio.as_ref() {
            audio.set_gain(gain);
        }
        // Pas d'écriture disque ici : le curseur appelle apply_gain_value à
        // chaque pixel déplacé. La sauvegarde se fait au relâchement, via
        // flush_settings().
    }

    pub fn apply_sample_rate(mut self: Pin<&mut Self>, hz: i32) {
        let hz = (hz.max(0) as u32).clamp(
            crate::audio::MIN_SAMPLE_RATE,
            crate::audio::MAX_SAMPLE_RATE,
        );
        self.as_mut().rust_mut().settings.sample_rate = hz;
        self.as_mut().set_sample_rate(hz as i32);
        self.as_mut().rebuild_audio("fréquence d'échantillonnage");
    }

    pub fn apply_interp_method(mut self: Pin<&mut Self>, method: i32) {
        let engine = crate::audio::EngineOptions {
            interp_method: method,
            cpu_cores: self.rust().cpu_cores,
        }
        .clamped();
        self.as_mut().rust_mut().settings.interp_method = engine.interp_method;
        self.as_mut().set_interp_method(engine.interp_method);
        self.as_mut().rebuild_audio("interpolation");
    }

    pub fn apply_cpu_cores(mut self: Pin<&mut Self>, cores: i32) {
        let engine = crate::audio::EngineOptions {
            interp_method: self.rust().interp_method,
            cpu_cores: cores,
        }
        .clamped();
        self.as_mut().rust_mut().settings.cpu_cores = engine.cpu_cores;
        self.as_mut().set_cpu_cores(engine.cpu_cores);
        self.as_mut().rebuild_audio("threads FluidSynth");
    }

    pub fn save_custom_preset(mut self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string().trim().to_string();
        if name.is_empty() {
            self.as_mut()
                .set_status(QString::from("Donnez un nom au preset avant de l'enregistrer."));
            return;
        }
        let fx = self.rust().settings.fx;
        let presets = &mut self.as_mut().rust_mut().settings.custom_presets;
        match presets.iter_mut().find(|preset| preset.name == name) {
            Some(existing) => existing.fx = fx,
            None => presets.push(crate::storage::CustomPreset {
                name: name.clone(),
                fx,
            }),
        }
        // Un nom existant est mis à jour, pas dupliqué.
        let json = custom_presets_json(&self.rust().settings.custom_presets);
        self.as_mut().set_custom_presets_json(QString::from(&json));
        self.as_mut().persist();
        self.as_mut().set_status(QString::from(&format!(
            "Preset « {name} » enregistré."
        )));
    }

    pub fn apply_custom_preset(mut self: Pin<&mut Self>, index: i32) {
        let Some(preset) = usize::try_from(index)
            .ok()
            .and_then(|index| self.rust().settings.custom_presets.get(index))
        else {
            return;
        };
        let name = preset.name.clone();
        let fx = crate::audio::SynthFxOptions {
            // La polyphonie reste celle de l'utilisateur, comme pour les
            // presets intégrés.
            polyphony: self.rust().polyphony,
            ..preset.fx
        }
        .clamped();
        self.as_mut().set_reverb_on(fx.reverb_on);
        self.as_mut().set_reverb_room_size(fx.reverb_room_size as f32);
        self.as_mut().set_reverb_damp(fx.reverb_damp as f32);
        self.as_mut().set_reverb_level(fx.reverb_level as f32);
        self.as_mut().set_reverb_width(fx.reverb_width as f32);
        self.as_mut().set_chorus_on(fx.chorus_on);
        self.as_mut().set_chorus_nr(fx.chorus_nr);
        self.as_mut().set_chorus_level(fx.chorus_level as f32);
        self.as_mut().set_chorus_speed(fx.chorus_speed as f32);
        self.as_mut().set_chorus_depth(fx.chorus_depth as f32);
        self.as_mut().set_chorus_type(fx.chorus_type);
        self.as_mut().set_polyphony(fx.polyphony);
        self.as_mut().apply_fx_options();
        self.as_mut().persist();
        self.as_mut()
            .set_status(QString::from(&format!("Preset « {name} » appliqué.")));
    }

    pub fn delete_custom_preset(mut self: Pin<&mut Self>, index: i32) {
        let Some(index) = usize::try_from(index).ok() else {
            return;
        };
        if index >= self.rust().settings.custom_presets.len() {
            return;
        }
        let removed = self.as_mut().rust_mut().settings.custom_presets.remove(index);
        let json = custom_presets_json(&self.rust().settings.custom_presets);
        self.as_mut().set_custom_presets_json(QString::from(&json));
        self.as_mut().persist();
        self.as_mut().set_status(QString::from(&format!(
            "Preset « {} » supprimé.",
            removed.name
        )));
    }

    /// Appelé par le Timer QML : rafraîchit la liste des périphériques et
    /// reprend le clavier lorsque l'observateur ALSA a signalé un changement.
    pub fn poll_device_changes(mut self: Pin<&mut Self>) {
        if !self.rust().devices_changed.swap(false, Ordering::SeqCst) {
            return;
        }
        let current = crate::audio::list_midi_inputs();
        if current == self.rust().last_midi_inputs {
            return;
        }
        self.as_mut().rust_mut().last_midi_inputs = current.clone();
        // Un clavier débranché n'enverra plus les Note off de ses touches :
        // sans cela elles resteraient allumées sur le clavier visuel.
        self.as_mut().rust_mut().notes.clear();
        let json: Vec<serde_json::Value> = current
            .iter()
            .map(|(id, label)| serde_json::json!({ "id": id, "label": label }))
            .collect();
        self.as_mut().set_midi_inputs_json(QString::from(
            &serde_json::to_string(&json).unwrap_or_else(|_| "[]".to_string()),
        ));
        self.as_mut().reconnect_midi_input();
    }

    /// Retrouve le clavier sélectionné après un rebranchement : son
    /// identifiant ALSA change, son libellé non. Ne fait rien si la
    /// reconnexion automatique est désactivée.
    fn reconnect_midi_input(mut self: Pin<&mut Self>) {
        // Une déconnexion explicite ne se réarme pas toute seule au
        // rebranchement du périphérique.
        if self.rust().user_disconnected {
            return;
        }
        let current = self.rust().settings.midi_input.clone();
        if current.is_empty() {
            return;
        }
        let inputs = crate::audio::list_midi_inputs();
        if inputs.iter().any(|(id, _)| id == &current) {
            return; // toujours branché
        }
        if !self.rust().settings.auto_reconnect {
            if self.rust().midi_connected {
                self.as_mut().rust_mut().silence_held_notes();
                self.as_mut().rust_mut().stop_midi_thread();
                self.as_mut().set_midi_connected(false);
                self.as_mut().set_status(QString::from(
                    "Clavier débranché (reconnexion automatique désactivée).",
                ));
            }
            return;
        }
        let label = self.rust().settings.midi_input_label.clone();
        let found = inputs
            .iter()
            .find(|(_, candidate)| !label.is_empty() && candidate == &label)
            .map(|(id, label)| (id.clone(), label.clone()));
        match found {
            Some((id, label)) => {
                self.as_mut().apply_midi_input(&QString::from(&id));
                self.as_mut()
                    .set_status(QString::from(&format!("Clavier rebranché : {label}")));
            }
            None => {
                // Le fil de lecture mourra de lui-même (plus de port) : on
                // reflète l'absence dès maintenant pour griser les boutons.
                if self.rust().midi_connected {
                    self.as_mut().rust_mut().silence_held_notes();
                    self.as_mut().rust_mut().stop_midi_thread();
                }
                self.as_mut().set_midi_connected(false);
                self.as_mut().set_status(QString::from(
                    "Clavier débranché — rebranchez-le, il sera repris automatiquement.",
                ));
            }
        }
    }

    /// Rafraîchit les compteurs de diagnostic (appelé par un Timer QML).
    pub fn refresh_audio_stats(mut self: Pin<&mut Self>) {
        let (underruns, active, peak) = match self.rust().audio.as_ref() {
            Some(audio) => (
                audio.stats.underruns.load(Ordering::Relaxed),
                audio.stats.active_voices.load(Ordering::Relaxed) as i32,
                audio.stats.peak_voices.load(Ordering::Relaxed) as i32,
            ),
            None => (0, 0, 0),
        };
        self.as_mut().set_underruns(underruns.min(i32::MAX as u64) as i32);
        self.as_mut().set_active_voices(active);
        self.as_mut().set_peak_voices(peak);
        self.as_mut().check_stream_health();
    }

    /// Appelé par le Timer rapide du clavier visuel : publie les touches
    /// enfoncées seulement quand la liste a changé, pour ne pas repeindre
    /// 88 touches trente fois par seconde sans raison.
    pub fn refresh_notes(mut self: Pin<&mut Self>) {
        let sustain = self.rust().notes.sustain();
        let pedal_value = self.rust().notes.pedal_value() as i32;
        if sustain != self.rust().sustain {
            self.as_mut().set_sustain(sustain);
        }
        if pedal_value != self.rust().pedal_value {
            self.as_mut().set_pedal_value(pedal_value);
        }
        let notes = self.rust().notes.notes();
        if notes == self.rust().last_notes {
            return;
        }
        let json = serde_json::to_string(&notes).unwrap_or_else(|_| "[]".to_string());
        self.as_mut().rust_mut().last_notes = notes;
        self.as_mut().set_notes_json(QString::from(&json));
    }

    /// Un flux qui ne rend plus aucune trame est mort (périphérique perdu,
    /// erreur du pilote) : on le relance au lieu d'exiger un redémarrage de
    /// l'application. Trois contrôles consécutifs (~2,4 s) pour éviter de
    /// relancer sur un simple hoquet ; une rafale d'erreurs du pilote
    /// (`POLLERR`) suffit, elle, à le condamner aussitôt.
    fn check_stream_health(mut self: Pin<&mut Self>) {
        let (frames, fatal) = match self.rust().audio.as_ref() {
            Some(audio) => (
                audio.stats.frames.load(Ordering::Relaxed),
                // Rafale d'erreurs du pilote (POLLERR…) : le flux est perdu.
                audio.stats.fatal.load(Ordering::Relaxed),
            ),
            None => {
                self.as_mut().rust_mut().stalled_polls = 0;
                return;
            }
        };
        if fatal {
            // Inutile d'attendre que les trames s'arrêtent : le pilote a déjà
            // condamné le flux et le rappelle en boucle serrée.
            self.as_mut().rust_mut().stalled_polls = 3;
        } else if frames == self.rust().last_frames {
            self.as_mut().rust_mut().stalled_polls += 1;
        } else {
            self.as_mut().rust_mut().stalled_polls = 0;
        }
        self.as_mut().rust_mut().last_frames = frames;
        if self.rust().stalled_polls < 3 {
            return;
        }
        // Un périphérique qui échoue à chaque réouverture ne doit pas être
        // relancé toutes les secondes : le délai double à chaque échec.
        let now = std::time::Instant::now();
        if let Some(last) = self.rust().last_rebuild {
            let wait = std::time::Duration::from_millis(self.rust().rebuild_backoff_ms.max(1_500));
            if now.duration_since(last) < wait {
                return;
            }
        }
        self.as_mut().rust_mut().stalled_polls = 0;
        self.as_mut().rust_mut().last_rebuild = Some(now);
        eprintln!("sortie audio immobile : relance du flux audio");
        match self.as_mut().rust_mut().rebuild_engine() {
            Ok(()) => {
                self.as_mut().rust_mut().rebuild_backoff_ms = 1_500;
                self.as_mut().rust_mut().last_frames = 0;
                let described = self
                    .rust()
                    .audio
                    .as_ref()
                    .map(|audio| audio.describe())
                    .unwrap_or_default();
                self.as_mut().set_status(QString::from(&format!(
                    "Sortie audio relancée automatiquement : {described}."
                )));
            }
            Err(err) => {
                let backoff = (self.rust().rebuild_backoff_ms.max(1_500) * 2).min(30_000);
                self.as_mut().rust_mut().rebuild_backoff_ms = backoff;
                self.as_mut().set_status(QString::from(&format!(
                    "Sortie audio perdue : {err} — nouvelle tentative dans {} s.",
                    backoff / 1000
                )));
            }
        }
    }

    /// Rétablit le son quand le clavier s'est mis en sourdine après un
    /// changement de Local Control : réabonne l'entrée, renvoie Local On et
    /// réinitialise les contrôleurs et les notes du clavier.
    pub fn restore_keyboard(mut self: Pin<&mut Self>) {
        let id = self.rust().settings.midi_input.clone();
        if id.is_empty() {
            self.as_mut().set_status(QString::from(
                "Aucun clavier sélectionné : choisissez-le dans Entrée MIDI.",
            ));
            return;
        }
        // Local On enregistré d'abord : apply_midi_input renvoie ce CC122.
        self.as_mut().rust_mut().settings.local_control = true;
        self.as_mut().set_local_control(true);
        self.as_mut().apply_midi_input(&QString::from(&id));

        // CC121 (réinitialisation des contrôleurs) et CC123 (toutes notes
        // coupées) : un clavier resté sur un état bizarre revient à la vie.
        for (param, value) in [(121u8, 0u8), (123u8, 0u8)] {
            if let Err(err) = crate::audio::send_control_change(&id, param, value) {
                self.as_mut()
                    .set_status(QString::from(&format!("Clavier rétabli partiellement : {err}")));
                return;
            }
        }
        self.as_mut().persist();
        // CC123 a coupé le son : le clavier visuel ne doit plus montrer de
        // touche tenue.
        self.as_mut().rust_mut().notes.clear();
        let message = "Clavier rétabli : Local On, contrôleurs réinitialisés, notes coupées.";
        self.as_mut().set_status(QString::from(message));
    }

    pub fn apply_buffer_frames(mut self: Pin<&mut Self>, frames: i32) {
        let frames = (frames.max(0) as u32).clamp(
            crate::audio::MIN_BUFFER_FRAMES,
            crate::audio::MAX_BUFFER_FRAMES,
        );
        self.as_mut().rust_mut().settings.buffer_frames = frames;
        self.as_mut().set_buffer_frames(frames as i32);
        self.as_mut().rebuild_audio("taille de tampon");
    }

    /// Recrée le flux audio après un changement de fréquence ou de tampon,
    /// puis affiche la configuration réellement obtenue.
    fn rebuild_audio(mut self: Pin<&mut Self>, subject: &str) {
        // PipeWire doit connaître la nouvelle latence avant l'ouverture du
        // flux, sinon il conserve son quantum précédent.
        crate::audio::sync_pipewire_latency(crate::audio::AudioConfig {
            sample_rate: self.rust().settings.sample_rate,
            buffer_frames: self.rust().settings.buffer_frames,
        });
        match self.as_mut().rust_mut().rebuild_engine() {
            Ok(()) => {
                let actual = self.rust().audio.as_ref().map(|audio| audio.config);
                let described = self
                    .rust()
                    .audio
                    .as_ref()
                    .map(|audio| audio.describe())
                    .unwrap_or_default();
                // Le pilote peut imposer une autre fréquence ou tailler le
                // tampon dans sa plage : l'interface montre alors la valeur
                // réellement obtenue, pas la demande initiale.
                if let Some(actual) = actual {
                    let settings = &mut self.as_mut().rust_mut().settings;
                    settings.sample_rate = actual.sample_rate;
                    settings.buffer_frames = actual.buffer_frames;
                }
                self.as_mut().set_sample_rate(actual.map(|a| a.sample_rate).unwrap_or(0) as i32);
                self.as_mut()
                    .set_buffer_frames(actual.map(|a| a.buffer_frames).unwrap_or(0) as i32);
                // Le nouveau moteur repart sur le preset enregistré, sinon
                // l'instrument choisi serait perdu à chaque réglage.
                let bank = self.rust().settings.bank;
                let program = self.rust().settings.program;
                if let Some(audio) = self.as_mut().rust_mut().audio.as_ref() {
                    audio.midi_program_change(0, bank, program);
                }
                self.as_mut().set_status(QString::from(&format!(
                    "{subject} appliquée : {described}."
                )));
            }
            Err(err) => self.as_mut().set_status(QString::from(&err)),
        }
        self.as_mut().persist();
    }

    /// Écrit les réglages courants sur disque. Appelé au relâchement des
    /// curseurs (plutôt qu'à chaque mouvement) et après les actions
    /// ponctuelles.
    pub fn flush_settings(mut self: Pin<&mut Self>) {
        self.as_mut().persist();
    }

    pub fn add_soundfont(mut self: Pin<&mut Self>, path: &QString) {
        let cleaned = clean_path(&path.to_string());
        if cleaned.is_empty() { return; }
        let cleaned = match crate::storage::import_soundfont_path(&cleaned) {
            Ok(path) => path,
            Err(err) => {
                self.as_mut().set_status(QString::from(&err));
                return;
            }
        };
        if crate::storage::validate_soundfont(&cleaned).is_err() {
            self.as_mut().set_status(QString::from(&format!("SoundFont invalide : {cleaned}")));
            return;
        }
        {
            let settings = &mut self.as_mut().rust_mut().settings;
            if !settings.soundfonts.contains(&cleaned) {
                settings.soundfonts.push(cleaned.clone());
            }
            if let Some(idx) = settings.soundfonts.iter().position(|p| p == &cleaned) {
                settings.active_soundfont = idx;
            }
            settings.soundfont = cleaned.clone();
        }
        self.as_mut().set_soundfont_path(QString::from(&cleaned));
        self.as_mut().set_soundfont_ok(true);
        // Même si le moteur échoue, le SoundFont reste ajouté à la liste :
        // il faut donc toujours publier la liste, persister et rafraîchir
        // l'interface, puis signaler l'échec moteur dans le statut.
        let engine_error = self.as_mut().rust_mut().rebuild_engine().err();
        // La liste ne contient que les presets du SoundFont nouvellement actif.
        self.as_mut().refresh_instruments_for_active();
        self.as_mut().persist();
        self.as_mut().refresh_devices();
        if let Some(err) = engine_error {
            self.as_mut().set_soundfont_ok(false);
            self.as_mut().set_status(QString::from(&format!("SoundFont ajouté mais moteur audio en échec : {err}")));
        } else {
            self.as_mut().set_status(QString::from(&format!("SoundFont ajouté : {cleaned}")));
        }
    }

    pub fn remove_soundfont(mut self: Pin<&mut Self>, index: i32) {
        let Some(index) = idx_from_i32(index) else { return };
        {
            let settings = &mut self.as_mut().rust_mut().settings;
            if settings.soundfonts.len() <= 1 { return; }
            if index >= settings.soundfonts.len() { return; }
            settings.soundfonts.remove(index);
            if index < settings.active_soundfont {
                // L'actif glisse d'une position : sans ce recul, il pointerait
                // sur le SoundFont suivant et la liste ne le suivrait pas.
                settings.active_soundfont -= 1;
            } else if settings.active_soundfont >= settings.soundfonts.len() {
                settings.active_soundfont = settings.soundfonts.len() - 1;
            }
            settings.soundfont = settings.soundfonts[settings.active_soundfont].clone();
        }
        // Le retrait de la liste est déjà effectif : publier la liste, le
        // SoundFont actif et la config même si le moteur audio échoue.
        let engine_error = self.as_mut().rust_mut().rebuild_engine().err();
        let active_index = i32_from_usize(self.rust().settings.active_soundfont);
        self.as_mut().set_active_soundfont(active_index);
        self.as_mut().refresh_instruments_for_active();
        self.as_mut().persist();
        self.as_mut().refresh_devices();
        if let Some(err) = engine_error {
            self.as_mut().set_status(QString::from(&format!("SoundFont retiré mais moteur audio en échec : {err}")));
        }
    }

    pub fn apply_active_soundfont(mut self: Pin<&mut Self>, index: i32) {
        let Some(index) = idx_from_i32(index) else { return };
        let mut ok = false;
        {
            let settings = &mut self.as_mut().rust_mut().settings;
            if index < settings.soundfonts.len() {
                settings.active_soundfont = index;
                settings.soundfont = settings.soundfonts[index].clone();
                ok = true;
            }
        }
        if ok {
            let soundfont = self.rust().settings.soundfont.clone();
            self.as_mut().set_active_soundfont(i32_from_usize(index));
            self.as_mut().set_soundfont_path(QString::from(&soundfont));
            if let Err(err) = self.as_mut().rust_mut().ensure_audio() {
                self.as_mut().set_status(QString::from(&format!("Moteur audio indisponible : {err}")));
            }
            if let Some(audio) = self.as_mut().rust_mut().audio.as_ref() {
                audio.set_active_soundfont(index);
            }
            // La liste d'instruments est réémise pour que l'interface se
            // mette à jour quand le SoundFont change.
            self.as_mut().refresh_instruments_for_active();
            self.as_mut().persist();
        }
    }

    pub fn apply_midi_input(mut self: Pin<&mut Self>, id: &QString) {
        // (Re)connexion explicite : on lève la suspension du rebranchement
        // automatique.
        self.as_mut().rust_mut().user_disconnected = false;
        // Couper les notes encore tenues de l'ancienne entrée, puis arrêter
        // son fil de lecture sans le joindre (poll court, 20 ms).
        self.as_mut().rust_mut().silence_held_notes();
        self.as_mut().rust_mut().stop_midi_thread();

        let id = id.to_string();
        // Le libellé est retenu : il survit au rebranchement, contrairement à
        // l'identifiant ALSA qui change ("24:0" devient "28:0").
        let label = crate::audio::list_midi_inputs()
            .into_iter()
            .find(|(input_id, _)| input_id == &id)
            .map(|(_, label)| label)
            .unwrap_or_default();
        {
            let settings = &mut self.as_mut().rust_mut().settings;
            settings.midi_input = id.clone();
            settings.midi_input_label = label;
        }
        self.as_mut().set_midi_input(QString::from(&id));

        if !id.is_empty() {
            // Ensure audio exists, puis route les notes vers la file stable :
            // elle reste valide si le flux est reconstruit ensuite.
            let _ = self.as_mut().rust_mut().ensure_audio();
            {
                let producer = self.rust().commands.clone();
                let held = Arc::clone(&self.rust().notes);
                let held_bank = Arc::clone(&self.rust().current_bank);
                let stop = Arc::new(AtomicBool::new(false));
                let handle = spawn_midi_reader(
                    id.clone(),
                    Arc::clone(&stop),
                    producer,
                    held,
                    held_bank,
                );
                let connected = handle.is_some();
                self.as_mut().rust_mut().midi_stop = Some(stop);
                self.as_mut().rust_mut().midi_thread = handle;
                self.as_mut().set_midi_connected(connected);
            }
        } else {
            self.as_mut().set_midi_connected(false);
        }
        self.as_mut().persist();
        if !id.is_empty() {
            let enabled = self.rust().settings.local_control;
            match crate::audio::send_local_control(&id, enabled) {
                Ok(msg) => self.as_mut().set_status(QString::from(&msg)),
                Err(err) => self.as_mut().set_status(QString::from(&err)),
            }
        }
    }

    /// Interroge le clavier connecté et publie sa fiche pour le popup
    /// « Info » : nom, modèle, identifiant, transport, nombre de touches
    /// (quand la réponse SysEx Yamaha le fournit) et fonctions utilisées.
    /// Refusé hors connexion : le bouton « Info » est déjà grisé, ceci est
    /// la garde côté Rust.
    pub fn request_keyboard_info(self: Pin<&mut Self>) {
        if !self.rust().midi_connected {
            return;
        }
        let port = self.rust().settings.midi_input.clone();
        if port.is_empty() {
            return;
        }
        // `keyboard_info` interroge le clavier en SysEx (attente jusqu'à
        // ~700 ms) : il ne doit pas bloquer le fil Qt. On le calcule sur un
        // fil d'arrière-plan, puis on publie le JSON via la file Qt.
        use cxx_qt::Threading as _;
        let qt_thread = self.qt_thread();
        std::thread::spawn(move || {
            let info = crate::audio::keyboard_info(&port);
            let json = serde_json::json!({
                "name": info.name,
                "model": if info.model.is_empty() { serde_json::Value::String("Non communiqué par le clavier".to_string()) } else { serde_json::Value::String(info.model) },
                "id": info.id_label,
                "transport": info.transport_label,
                "keys": if info.keys_label.is_empty() { "Non exposé par USB ni par le bus MIDI (aucune réponse SysEx)".to_string() } else { info.keys_label },
                "sysex": info.sysex_reply,
                "usb": {
                    "manufacturer": info.usb_manufacturer,
                    "product": info.usb_product,
                    "id": info.usb_id,
                    "serial": info.usb_serial,
                    "version": info.usb_version,
                    "speed": info.usb_speed,
                    "bus": info.usb_bus,
                    "interfaces": info.usb_interfaces,
                },
                "midi_bus": {
                    "card": info.midi_card,
                    "rawmidi": info.midi_rawmidi,
                    "client": info.midi_seq_client,
                    "port": info.midi_seq_port,
                },
                "functions": info.functions,
            });
            let text = serde_json::to_string(&json).unwrap_or_else(|_| "{}".to_string());
            // `.ok()` plutôt que panic si l'objet a été détruit entre-temps.
            let _ = qt_thread.queue(move |mut q| {
                q.as_mut().set_keyboard_info_json(QString::from(&text));
            });
        });
    }


    /// Arrête le fil de lecture MIDI sans oublier le clavier sélectionné :
    /// « Connecter » pourra le reprendre, et le Local control se fige
    /// (grisé) tant qu'aucune entrée n'est active.
    pub fn disconnect_midi(mut self: Pin<&mut Self>) {
        // Couper le son d'abord (la file est encore validée), puis arrêter le
        // fil de lecture sans le joindre : la boucle poll 20 ms voit le drapeau.
        self.as_mut().rust_mut().silence_held_notes();
        self.as_mut().rust_mut().stop_midi_thread();
        self.as_mut().rust_mut().user_disconnected = true;
        self.as_mut().set_midi_connected(false);
        self.as_mut()
            .set_status(QString::from("Clavier déconnecté."));
    }

    pub fn refresh_devices(mut self: Pin<&mut Self>) {
        let outs = list_output_devices();
        self.as_mut().set_output_devices_json(QString::from(&serde_json::to_string(&outs).unwrap_or_else(|_| "[]".to_string())));
        let midis = list_midi_inputs();
        self.as_mut().rust_mut().last_midi_inputs = midis.clone();
        let midi_json: Vec<serde_json::Value> = midis.iter().map(|(id, label)| serde_json::json!({"id": id, "label": label})).collect();
        self.as_mut().set_midi_inputs_json(QString::from(&serde_json::to_string(&midi_json).unwrap_or_else(|_| "[]".to_string())));
        let sfs = self.rust().settings.soundfonts.clone();
        let output_device = self.rust().settings.output_device.clone();
        let gain = self.rust().settings.gain;
        let active = i32_from_usize(self.rust().settings.active_soundfont);
        let midi_input = self.rust().settings.midi_input.clone();
        let local_control = self.rust().settings.local_control;
        let auto_reconnect = self.rust().settings.auto_reconnect;
        self.as_mut().set_soundfonts_json(QString::from(&serde_json::to_string(&sfs).unwrap_or_else(|_| "[]".to_string())));
        self.as_mut().set_output_device(QString::from(&output_device));
        self.as_mut().set_gain(gain);
        self.as_mut().set_active_soundfont(active);
        self.as_mut().set_midi_input(QString::from(&midi_input));
        self.as_mut().set_local_control(local_control);
        self.as_mut().set_auto_reconnect(auto_reconnect);
    }

    pub fn apply_local_control(mut self: Pin<&mut Self>, enabled: bool) {
        let previous = self.rust().settings.local_control;
        let port = self.rust().settings.midi_input.clone();
        let mut kept = enabled;
        if port.is_empty() {
            // Rien à envoyer : le choix est mémorisé et partira au branchement
            // (apply_midi_input renvoie alors l'état enregistré).
            self.as_mut().set_status(QString::from(&format!(
                "Local control {} enregistré, mais aucun clavier sélectionné : {}",
                if enabled { "On" } else { "Off" },
                crate::audio::describe_yamaha_port()
            )));
        } else {
            match crate::audio::send_local_control(&port, enabled) {
                Ok(message) => {
                    self.as_mut().set_status(QString::from(&message));
                }
                Err(err) => {
                    // Le clavier n'a pas reçu le message : afficher le nouvel
                    // état serait mentir. Le commutateur revient à ce que le
                    // clavier a réellement comme réglage.
                    kept = previous;
                    self.as_mut().set_status(QString::from(&format!(
                        "{err} — le commutateur reste sur Local {}",
                        if previous { "On" } else { "Off" }
                    )));
                }
            }
        }
        self.as_mut().rust_mut().settings.local_control = kept;
        self.as_mut().set_local_control(kept);
        self.as_mut().persist();
    }

    pub fn apply_auto_reconnect(mut self: Pin<&mut Self>, enabled: bool) {
        self.as_mut().rust_mut().settings.auto_reconnect = enabled;
        self.as_mut().set_auto_reconnect(enabled);
        self.as_mut().persist();
        self.as_mut().set_status(QString::from(&if enabled {
            "Reconnexion automatique activée.".to_string()
        } else {
            "Reconnexion automatique désactivée.".to_string()
        }));
    }

    pub fn apply_fx_options(mut self: Pin<&mut Self>) {
        let fx = SynthFxOptions {
            reverb_on: self.rust().reverb_on,
            reverb_room_size: self.rust().reverb_room_size as f64,
            reverb_damp: self.rust().reverb_damp as f64,
            reverb_level: self.rust().reverb_level as f64,
            reverb_width: self.rust().reverb_width as f64,
            chorus_on: self.rust().chorus_on,
            chorus_nr: self.rust().chorus_nr,
            chorus_level: self.rust().chorus_level as f64,
            chorus_speed: self.rust().chorus_speed as f64,
            chorus_depth: self.rust().chorus_depth as f64,
            chorus_type: self.rust().chorus_type,
            polyphony: self.rust().polyphony,
        }
        .clamped();
        self.as_mut().rust_mut().settings.fx = fx;
        // Reflète les bornes FluidSynth dans les propriétés QML.
        self.as_mut().set_reverb_on(fx.reverb_on);
        self.as_mut().set_reverb_room_size(fx.reverb_room_size as f32);
        self.as_mut().set_reverb_damp(fx.reverb_damp as f32);
        self.as_mut().set_reverb_level(fx.reverb_level as f32);
        self.as_mut().set_reverb_width(fx.reverb_width as f32);
        self.as_mut().set_chorus_on(fx.chorus_on);
        self.as_mut().set_chorus_nr(fx.chorus_nr);
        self.as_mut().set_chorus_level(fx.chorus_level as f32);
        self.as_mut().set_chorus_speed(fx.chorus_speed as f32);
        self.as_mut().set_chorus_depth(fx.chorus_depth as f32);
        self.as_mut().set_chorus_type(fx.chorus_type);
        self.as_mut().set_polyphony(fx.polyphony);
        if let Some(audio) = self.as_mut().rust_mut().audio.as_ref() {
            audio.set_fx_options(fx);
        }
        // Sauvegarde différée au relâchement du curseur (flush_settings).
    }

    pub fn apply_fx_preset(mut self: Pin<&mut Self>, index: i32) {
        let Some(preset) = usize::try_from(index)
            .ok()
            .and_then(|index| crate::audio::FX_PRESETS.get(index))
        else {
            return;
        };
        // Le préréglage ne touche pas à la polyphonie choisie par l'utilisateur.
        let fx = crate::audio::SynthFxOptions {
            polyphony: self.rust().polyphony,
            ..preset.options
        }
        .clamped();
        let name = preset.name;
        self.as_mut().set_reverb_on(fx.reverb_on);
        self.as_mut().set_reverb_room_size(fx.reverb_room_size as f32);
        self.as_mut().set_reverb_damp(fx.reverb_damp as f32);
        self.as_mut().set_reverb_level(fx.reverb_level as f32);
        self.as_mut().set_reverb_width(fx.reverb_width as f32);
        self.as_mut().set_chorus_on(fx.chorus_on);
        self.as_mut().set_chorus_nr(fx.chorus_nr);
        self.as_mut().set_chorus_level(fx.chorus_level as f32);
        self.as_mut().set_chorus_speed(fx.chorus_speed as f32);
        self.as_mut().set_chorus_depth(fx.chorus_depth as f32);
        self.as_mut().set_chorus_type(fx.chorus_type);
        self.as_mut().set_polyphony(fx.polyphony);
        // Réutilise le chemin unique d'application, puis sauvegarde tout de
        // suite : un préréglage est une action ponctuelle, pas un glissement.
        self.as_mut().apply_fx_options();
        self.as_mut().persist();
        self.as_mut().set_status(QString::from(&format!(
            "Préréglage « {name} » appliqué."
        )));
    }

    fn persist(mut self: Pin<&mut Self>) {
        let config = crate::storage::ConfigFile {
            settings: self.rust().settings.clone(),
        };
        if let Err(err) = crate::storage::save(&config) {
            self.as_mut().set_status(QString::from(&err));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NoteState, clean_path, sanitized_gain};

    /// URI SAF Android : les percent-encodages doivent survivre (sinon
    /// ContentResolver ne retrouve plus le document choisi).
    #[test]
    fn clean_path_preserves_android_content_uri() {
        let uri = "content://com.android.externalstorage.documents/document/primary%3ADownload%2Fmon%20son.sf2";
        assert_eq!(clean_path(&format!("  {uri}  ")), uri);
        assert_eq!(clean_path("file:///tmp/mon%20son.sf2"), "/tmp/mon son.sf2");
    }

    /// E30 (gain) : NaN/inf/négatif sont rejetés (None = garder l'ancien
    /// réglage), les valeurs valides sont plafonnées à MAX_GAIN, zéro
    /// (silence légitime) est conservé.
    #[test]
    fn sanitized_gain_rejects_non_finite_and_negative() {
        assert_eq!(sanitized_gain(f32::NAN), None);
        assert_eq!(sanitized_gain(f32::INFINITY), None);
        assert_eq!(sanitized_gain(f32::NEG_INFINITY), None);
        assert_eq!(sanitized_gain(-1.0), None);
        assert_eq!(sanitized_gain(0.0), Some(0.0));
        assert_eq!(sanitized_gain(0.5), Some(0.5));
        assert_eq!(sanitized_gain(999.0), Some(crate::audio::MAX_GAIN));
    }

    /// E30 (notes coincées) : une note relâchée sous pédale reste dans
    /// l'ensemble soutenu ; `clear()` (chemin de silence à la déconnexion)
    /// vide tout — visuel et état soutenu — sans rien laisser sonner.
    #[test]
    fn clear_releases_held_and_sustained_notes() {
        let state = NoteState::default();
        state.press(60);
        state.set_pedal(127);
        state.release(60); // soutenue par la pédale
        state.press(64);
        assert_eq!(state.notes(), vec![60, 64]);
        assert_eq!(state.held_notes(), vec![60, 64]);
        state.clear();
        assert!(state.notes().is_empty(), "aucune note ne doit rester coincée après clear");
        assert!(!state.sustain());
        assert_eq!(state.pedal_value(), 0);
    }

    #[test]
    fn notes_span_both_bit_words() {
        let state = NoteState::default();
        for note in [0u8, 63, 64, 127] {
            state.press(note);
        }
        assert_eq!(state.notes(), vec![0, 63, 64, 127]);
        state.release(64);
        state.release(63);
        assert_eq!(state.notes(), vec![0, 127]);
        state.clear();
        assert!(state.notes().is_empty());
    }
}
