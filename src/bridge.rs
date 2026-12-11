#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, alarms_json)]
        #[qproperty(bool, ringing)]
        #[qproperty(QString, ringing_time)]
        #[qproperty(QString, ringing_label)]
        #[qproperty(QString, status_text)]
        #[qproperty(QString, soundfont_path)]
        #[qproperty(bool, soundfont_ok)]
        #[qproperty(QString, instruments_json)]
        #[qproperty(i32, program)]
        #[qproperty(f32, volume)]
        #[qproperty(i32, snooze_minutes)]
        #[qproperty(QString, output_device)]
        #[qproperty(f32, gain)]
        #[qproperty(bool, local_control)]
        #[qproperty(i32, active_soundfont)]
        #[qproperty(QString, midi_input)]
        #[qproperty(QString, output_devices_json)]
        #[qproperty(QString, midi_inputs_json)]
        #[qproperty(QString, soundfonts_json)]
        type AlarmController = super::AlarmControllerRust;

        #[qinvokable]
        fn start_scheduler(self: Pin<&mut AlarmController>);

        #[qinvokable]
        fn save_alarm(
            self: Pin<&mut AlarmController>,
            hour: i32,
            minute: i32,
            days: i32,
            enabled: bool,
            label: &QString,
            program: i32,
            id: i64,
        ) -> i64;

        #[qinvokable]
        fn delete_alarm(self: Pin<&mut AlarmController>, id: i64);

        #[qinvokable]
        fn set_alarm_enabled(self: Pin<&mut AlarmController>, id: i64, enabled: bool);

        #[qinvokable]
        fn set_soundfont(self: Pin<&mut AlarmController>, path: &QString);

        #[qinvokable]
        fn choose_program(self: Pin<&mut AlarmController>, program: i32);

        #[qinvokable]
        fn apply_volume(self: Pin<&mut AlarmController>, volume: f32);

        #[qinvokable]
        fn apply_snooze_minutes(self: Pin<&mut AlarmController>, minutes: i32);

        #[qinvokable]
        fn preview_sound(self: Pin<&mut AlarmController>);

        #[qinvokable]
        fn stop_alarm(self: Pin<&mut AlarmController>);

        #[qinvokable]
        fn snooze(self: Pin<&mut AlarmController>);

        #[qinvokable]
        fn apply_output_device(self: Pin<&mut AlarmController>, name: &QString);

        #[qinvokable]
        fn apply_gain_value(self: Pin<&mut AlarmController>, gain: f32);

        #[qinvokable]
        fn add_soundfont(self: Pin<&mut AlarmController>, path: &QString);

        #[qinvokable]
        fn remove_soundfont(self: Pin<&mut AlarmController>, index: i32);

        #[qinvokable]
        fn apply_active_soundfont(self: Pin<&mut AlarmController>, index: i32);

        #[qinvokable]
        fn apply_midi_input(self: Pin<&mut AlarmController>, id: &QString);

        #[qinvokable]
        fn refresh_devices(self: Pin<&mut AlarmController>);

        #[qinvokable]
        fn apply_local_control(self: Pin<&mut AlarmController>, enabled: bool);

    }

    impl cxx_qt::Threading for AlarmController {}
}

use crate::audio::{AudioCommand, SynthAudio, list_midi_inputs, list_output_devices};
use alsa;
use ringbuf::traits::Producer;
use crate::scheduler::{take_due, FireEvent, SharedSchedule, SnoozeRequest};
use crate::storage::{Alarm, ConfigFile, Settings};
use crate::timeutil;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Instruments General MIDI proposés dans l'interface (programme 0–127).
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

fn instruments_json() -> String {
    let values: Vec<serde_json::Value> = INSTRUMENTS
        .iter()
        .map(|(name, program)| serde_json::json!({ "name": name, "program": program }))
        .collect();
    serde_json::to_string(&values).unwrap_or_else(|_| "[]".to_string())
}

/// Décode une URL `file://` venant d'un sélecteur de fichiers Qt.
fn clean_path(raw: &str) -> String {
    let text = raw.strip_prefix("file://").unwrap_or(raw);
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

pub struct AlarmControllerRust {
    alarms_json: QString,
    ringing: bool,
    ringing_time: QString,
    ringing_label: QString,
    status_text: QString,
    soundfont_path: QString,
    soundfont_ok: bool,
    instruments_json: QString,
    program: i32,
    volume: f32,
    snooze_minutes: i32,
    output_device: QString,
    gain: f32,
    local_control: bool,
    active_soundfont: i32,
    midi_input: QString,
    output_devices_json: QString,
    midi_inputs_json: QString,
    soundfonts_json: QString,

    settings: Settings,
    schedule: Arc<Mutex<SharedSchedule>>,
    audio: Option<SynthAudio>,
    midi_stop: Option<Arc<AtomicBool>>,
    midi_thread: Option<std::thread::JoinHandle<()>>,
    scheduler_started: Arc<AtomicBool>,
    active_program: u8,
    active_label: String,
}

impl Default for AlarmControllerRust {
    fn default() -> Self {
        let config = crate::storage::load();
        let alarms_json =
            serde_json::to_string(&config.alarms).unwrap_or_else(|_| "[]".to_string());
        let soundfont_ok = crate::storage::validate_soundfont(&config.settings.soundfont).is_ok();
        let status = if soundfont_ok {
            if config.alarms.is_empty() {
                "Prêt — ajoutez votre première alarme.".to_string()
            } else {
                format!("Prêt — {} alarme(s) configurée(s).", config.alarms.len())
            }
        } else {
            "SoundFont introuvable : choisissez un fichier .sf2 dans Réglages.".to_string()
        };

        Self {
            alarms_json: QString::from(&alarms_json),
            ringing: false,
            ringing_time: QString::from("--:--"),
            ringing_label: QString::from(""),
            status_text: QString::from(&status),
            soundfont_path: QString::from(&config.settings.soundfont),
            soundfont_ok,
            instruments_json: QString::from(&instruments_json()),
            program: config.settings.program as i32,
            volume: config.settings.volume,
            snooze_minutes: config.settings.snooze_minutes,
            output_device: QString::from(&config.settings.output_device),
            gain: config.settings.gain,
            local_control: config.settings.local_control,
            active_soundfont: config.settings.active_soundfont as i32,
            midi_input: QString::from(&config.settings.midi_input),
            output_devices_json: QString::from("[]"),
            midi_inputs_json: QString::from("[]"),
            soundfonts_json: QString::from(&serde_json::to_string(&config.settings.soundfonts).unwrap_or_else(|_| "[]".to_string())),
            schedule: Arc::new(Mutex::new(SharedSchedule::new(config.alarms))),
            settings: config.settings,
            audio: None,
            midi_stop: None,
            midi_thread: None,
            scheduler_started: Arc::new(AtomicBool::new(false)),
            active_program: 11,
            active_label: "Réveil".to_string(),
        }
    }
}

impl AlarmControllerRust {
    fn ensure_audio(&mut self) -> Result<(), String> {
        // Rebuild if needed.
        self.audio = None;
        let audio = SynthAudio::new(
            &self.settings.soundfonts,
            self.settings.active_soundfont,
            &self.settings.output_device,
            self.settings.gain,
        )?;
        self.audio = Some(audio);
        Ok(())
    }
}

impl qobject::AlarmController {
    pub fn start_scheduler(mut self: Pin<&mut Self>) {
        if self
            .rust()
            .scheduler_started
            .swap(true, Ordering::SeqCst)
        {
            return;
        }

        self.as_mut().refresh_devices();
        let midi_id = self.rust().settings.midi_input.clone();
        if !midi_id.is_empty() {
            self.as_mut().apply_midi_input(&QString::from(&midi_id));
        }

        let schedule = Arc::clone(&self.rust().schedule);
        let qt_thread = self.qt_thread();

        thread::spawn(move || loop {
            thread::sleep(Duration::from_millis(500));
            let event = {
                let now = timeutil::now();
                match schedule.lock() {
                    Ok(mut shared) => take_due(&mut shared, &now),
                    Err(_) => break,
                }
            };

            if let Some(event) = event {
                if qt_thread
                    .queue(move |mut qobj| qobj.as_mut().fire_alarm(event))
                    .is_err()
                {
                    break;
                }
            }
        });
    }

    pub fn save_alarm(
        mut self: Pin<&mut Self>,
        hour: i32,
        minute: i32,
        days: i32,
        enabled: bool,
        label: &QString,
        program: i32,
        id: i64,
    ) -> i64 {
        let hour = hour.clamp(0, 23) as u8;
        let minute = minute.clamp(0, 59) as u8;
        let days = (days.clamp(0, 127)) as u8;
        let program = program.clamp(0, 127) as u8;
        let mut label = label.to_string();
        label = label.trim().to_string();
        if label.is_empty() {
            label = "Réveil".to_string();
        }

        let mut saved_id = id;
        {
            let mut schedule = self.rust().schedule.lock().expect("planning verrouillé");
            if id > 0 {
                if let Some(alarm) = schedule
                    .alarms
                    .iter_mut()
                    .find(|alarm| alarm.id == id as u64)
                {
                    alarm.hour = hour;
                    alarm.minute = minute;
                    alarm.days = days;
                    alarm.enabled = enabled;
                    alarm.label = label;
                    alarm.program = program;
                }
            } else {
                let next_id = schedule
                    .alarms
                    .iter()
                    .map(|alarm| alarm.id)
                    .max()
                    .unwrap_or(0)
                    + 1;
                schedule.alarms.push(Alarm {
                    id: next_id,
                    hour,
                    minute,
                    days,
                    enabled,
                    label,
                    program,
                });
                saved_id = next_id as i64;
            }
        }

        self.as_mut().persist();
        self.as_mut().set_status_text(QString::from(&format!(
            "Alarme enregistrée : {:02}:{:02}.",
            hour, minute
        )));
        saved_id
    }

    pub fn delete_alarm(mut self: Pin<&mut Self>, id: i64) {
        {
            let mut schedule = self.rust().schedule.lock().expect("planning verrouillé");
            schedule.alarms.retain(|alarm| alarm.id != id as u64);
        }
        self.as_mut().persist();
        self.as_mut()
            .set_status_text(QString::from("Alarme supprimée."));
    }

    pub fn set_alarm_enabled(mut self: Pin<&mut Self>, id: i64, enabled: bool) {
        {
            let mut schedule = self.rust().schedule.lock().expect("planning verrouillé");
            if let Some(alarm) = schedule.alarms.iter_mut().find(|a| a.id == id as u64) {
                alarm.enabled = enabled;
            }
        }
        self.as_mut().persist();
    }

    pub fn set_soundfont(mut self: Pin<&mut Self>, path: &QString) {
        self.as_mut().add_soundfont(path);
    }

    pub fn choose_program(mut self: Pin<&mut Self>, program: i32) {
        let program = program.clamp(0, 127) as u8;
        self.as_mut().rust_mut().settings.program = program;
        self.as_mut().set_program(program as i32);
        self.as_mut().persist();
    }

    pub fn apply_volume(mut self: Pin<&mut Self>, volume: f32) {
        let volume = volume.clamp(0.0, 1.0);
        self.as_mut().rust_mut().settings.volume = volume;
        self.as_mut().set_volume(volume);
        self.as_mut().persist();
    }

    pub fn apply_snooze_minutes(mut self: Pin<&mut Self>, minutes: i32) {
        let minutes = minutes.clamp(1, 30);
        self.as_mut().rust_mut().settings.snooze_minutes = minutes;
        self.as_mut().set_snooze_minutes(minutes);
        self.as_mut().persist();
    }

    pub fn preview_sound(mut self: Pin<&mut Self>) {
        let program = self.rust().settings.program;
        let volume = self.rust().settings.volume;
        match self.as_mut().rust_mut().ensure_audio() {
            Ok(()) => {
                if let Some(audio) = self.as_mut().rust_mut().audio.as_mut() {
                    audio.start_alarm(program, volume, 4.0);
                }
                self.as_mut().set_soundfont_ok(true);
                self.as_mut().set_status_text(QString::from(
                    "Essai de la sonnerie (4 secondes)…",
                ));
            }
            Err(err) => {
                self.as_mut().set_soundfont_ok(false);
                self.as_mut().set_status_text(QString::from(&err));
            }
        }
    }

    pub fn stop_alarm(mut self: Pin<&mut Self>) {
        if let Some(audio) = self.as_mut().rust_mut().audio.as_mut() {
            audio.stop_alarm();
        }
        self.as_mut().set_ringing(false);
        self.as_mut()
            .set_status_text(QString::from("Alarme arrêtée."));
    }

    pub fn snooze(mut self: Pin<&mut Self>) {
        let minutes = i64::from(self.rust().settings.snooze_minutes.max(1));
        let deadline = timeutil::now().unix + minutes * 60;
        let label = self.rust().active_label.clone();
        let program = self.rust().active_program;

        {
            let mut schedule = self.rust().schedule.lock().expect("planning verrouillé");
            schedule.snooze = Some(SnoozeRequest {
                deadline_unix: deadline,
                label,
                program,
            });
        }

        if let Some(audio) = self.as_mut().rust_mut().audio.as_mut() {
            audio.stop_alarm();
        }
        self.as_mut().set_ringing(false);
        self.as_mut().set_status_text(QString::from(&format!(
            "Rappel programmé à {}.",
            timeutil::format_hhmm(deadline)
        )));
    }

    pub fn apply_output_device(mut self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        self.as_mut().rust_mut().settings.output_device = name.clone();
        self.as_mut().set_output_device(QString::from(&name));
        self.as_mut().rust_mut().audio = None;
        let _ = self.as_mut().rust_mut().ensure_audio();
        self.as_mut().persist();
        self.as_mut().refresh_devices();
    }

    pub fn apply_gain_value(mut self: Pin<&mut Self>, gain: f32) {
        let gain = gain.clamp(0.0, 2.0);
        self.as_mut().rust_mut().settings.gain = gain;
        self.as_mut().set_gain(gain);
        if let Some(audio) = self.as_mut().rust_mut().audio.as_ref() {
            audio.set_gain(gain);
        }
        self.as_mut().persist();
    }

    pub fn add_soundfont(mut self: Pin<&mut Self>, path: &QString) {
        let cleaned = clean_path(&path.to_string());
        if cleaned.is_empty() { return; }
        if crate::storage::validate_soundfont(&cleaned).is_err() {
            self.as_mut().set_status_text(QString::from(&format!("SoundFont invalide : {cleaned}")));
            return;
        }
        {
            let mut settings = &mut self.as_mut().rust_mut().settings;
            if !settings.soundfonts.contains(&cleaned) {
                settings.soundfonts.push(cleaned.clone());
            }
            if let Some(idx) = settings.soundfonts.iter().position(|p| p == &cleaned) {
                settings.active_soundfont = idx;
            }
            settings.soundfont = cleaned.clone();
        }
        self.as_mut().rust_mut().audio = None;
        let _ = self.as_mut().rust_mut().ensure_audio();
        self.as_mut().persist();
        self.as_mut().refresh_devices();
        self.as_mut().set_status_text(QString::from(&format!("SoundFont ajouté : {cleaned}")));
    }

    pub fn remove_soundfont(mut self: Pin<&mut Self>, index: i32) {
        let index = index as usize;
        let mut do_rebuild = false;
        {
            let settings = &mut self.as_mut().rust_mut().settings;
            if settings.soundfonts.len() <= 1 { return; }
            if index >= settings.soundfonts.len() { return; }
            settings.soundfonts.remove(index);
            if settings.active_soundfont >= settings.soundfonts.len() {
                settings.active_soundfont = settings.soundfonts.len() - 1;
            }
            settings.soundfont = settings.soundfonts[settings.active_soundfont].clone();
            do_rebuild = true;
        }
        if do_rebuild {
            self.as_mut().rust_mut().audio = None;
            let _ = self.as_mut().rust_mut().ensure_audio();
            self.as_mut().persist();
            self.as_mut().refresh_devices();
        }
    }

    pub fn apply_active_soundfont(mut self: Pin<&mut Self>, index: i32) {
        let index = index as usize;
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
            self.as_mut().set_active_soundfont(index as i32);
            if let Some(audio) = self.as_mut().rust_mut().audio.as_ref() {
                audio.set_active_soundfont(index);
            }
            self.as_mut().persist();
        }
    }

    pub fn apply_midi_input(mut self: Pin<&mut Self>, id: &QString) {
        // Stop previous thread.
        if let Some(stop) = self.as_mut().rust_mut().midi_stop.take() {
            stop.store(true, Ordering::SeqCst);
        }
        if let Some(handle) = self.as_mut().rust_mut().midi_thread.take() {
            let _ = handle.join();
        }

        let id = id.to_string();
        self.as_mut().rust_mut().settings.midi_input = id.clone();
        self.as_mut().set_midi_input(QString::from(&id));

        if !id.is_empty() {
            // Ensure audio exists for the producer.
            let _ = self.as_mut().rust_mut().ensure_audio();
            if let Some(audio) = self.as_mut().rust_mut().audio.as_ref() {
                let producer = Arc::clone(&audio.producer);
                let stop = Arc::new(AtomicBool::new(false));
                let stop_clone = Arc::clone(&stop);
                let handle = std::thread::spawn(move || {
                    use std::ffi::CStr;
                    let seq = match alsa::seq::Seq::open(None, None, true) {
                        Ok(s) => s,
                        Err(_) => return,
                    };
                    let _ = seq.set_client_name(CStr::from_bytes_with_nul(b"synth-alarm\0").unwrap());
                    let our_port = match seq.create_simple_port(
                        CStr::from_bytes_with_nul(b"synth-alarm in\0").unwrap(),
                        alsa::seq::PortCap::WRITE | alsa::seq::PortCap::SUBS_WRITE,
                        alsa::seq::PortType::MIDI_GENERIC,
                    ) {
                        Ok(p) => p,
                        Err(_) => return,
                    };
                    // Parse "client:port"
                    let parts: Vec<&str> = id.split(':').collect();
                    if parts.len() != 2 { return; }
                    let src_client: i32 = parts[0].parse().unwrap_or(-1);
                    let src_port: i32 = parts[1].parse().unwrap_or(-1);
                    if src_client < 0 || src_port < 0 { return; }

                    let mut ps = match alsa::seq::PortSubscribe::empty() {
                        Ok(p) => p,
                        Err(_) => return,
                    };
                    ps.set_sender(alsa::seq::Addr { client: src_client, port: src_port });
                    let our_client = seq.client_id().unwrap_or(-1);
                    ps.set_dest(alsa::seq::Addr { client: our_client, port: our_port });
                    let _ = seq.subscribe_port(&ps);

                    let mut input = seq.input();
                    while !stop_clone.load(Ordering::Relaxed) {
                        match input.event_input_pending(true) {
                            Ok(n) if n > 0 => {
                                if let Ok(ev) = input.event_input() {
                                    use alsa::seq::{EvCtrl, EvNote};
                                    match ev.get_type() {
                                        alsa::seq::EventType::Noteon => {
                                            if let Some(n) = ev.get_data::<EvNote>() {
                                                if n.velocity == 0 {
                                                    if let Ok(mut p) = producer.lock() {
                                                        let _ = p.try_push(AudioCommand::MidiNoteOff { channel: n.channel, note: n.note });
                                                    }
                                                } else if let Ok(mut p) = producer.lock() {
                                                    let _ = p.try_push(AudioCommand::MidiNoteOn { channel: n.channel, note: n.note, velocity: n.velocity });
                                                }
                                            }
                                        }
                                        alsa::seq::EventType::Noteoff => {
                                            if let Some(n) = ev.get_data::<EvNote>() {
                                                if let Ok(mut p) = producer.lock() {
                                                    let _ = p.try_push(AudioCommand::MidiNoteOff { channel: n.channel, note: n.note });
                                                }
                                            }
                                        }
                                        alsa::seq::EventType::Pgmchange => {
                                            if let Some(c) = ev.get_data::<EvCtrl>() {
                                                if let Ok(mut p) = producer.lock() {
                                                    let _ = p.try_push(AudioCommand::MidiProgramChange { channel: c.channel, program: c.value as u8 });
                                                }
                                            }
                                        }
                                        alsa::seq::EventType::Controller => {
                                            if let Some(c) = ev.get_data::<EvCtrl>() {
                                                if c.param == 120 || c.param == 123 {
                                                    if let Ok(mut p) = producer.lock() {
                                                        let _ = p.try_push(AudioCommand::MidiAllNotesOff);
                                                    }
                                                }
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            _ => {
                                std::thread::sleep(std::time::Duration::from_millis(1));
                            }
                        }
                    }
                });
                self.as_mut().rust_mut().midi_stop = Some(stop);
                self.as_mut().rust_mut().midi_thread = Some(handle);
            }
        }
        self.as_mut().persist();
    }

    pub fn refresh_devices(mut self: Pin<&mut Self>) {
        let outs = list_output_devices();
        self.as_mut().set_output_devices_json(QString::from(&serde_json::to_string(&outs).unwrap_or_else(|_| "[]".to_string())));
        let midis = list_midi_inputs();
        let midi_json: Vec<serde_json::Value> = midis.iter().map(|(id, label)| serde_json::json!({"id": id, "label": label})).collect();
        self.as_mut().set_midi_inputs_json(QString::from(&serde_json::to_string(&midi_json).unwrap_or_else(|_| "[]".to_string())));
        let sfs = self.rust().settings.soundfonts.clone();
        let output_device = self.rust().settings.output_device.clone();
        let gain = self.rust().settings.gain;
        let active = self.rust().settings.active_soundfont as i32;
        let midi_input = self.rust().settings.midi_input.clone();
        let local_control = self.rust().settings.local_control;
        self.as_mut().set_soundfonts_json(QString::from(&serde_json::to_string(&sfs).unwrap_or_else(|_| "[]".to_string())));
        self.as_mut().set_output_device(QString::from(&output_device));
        self.as_mut().set_gain(gain);
        self.as_mut().set_active_soundfont(active);
        self.as_mut().set_midi_input(QString::from(&midi_input));
        self.as_mut().set_local_control(local_control);
    }

    pub fn apply_local_control(mut self: Pin<&mut Self>, enabled: bool) {
        self.as_mut().rust_mut().settings.local_control = enabled;
        self.as_mut().set_local_control(enabled);
        let port = self.rust().settings.midi_input.clone();
        if !port.is_empty() {
            match crate::audio::send_local_control(&port, enabled) {
                Ok(()) => {}
                Err(err) => self.as_mut().set_status_text(QString::from(&err)),
            }
        }
        self.as_mut().persist();
    }

    fn fire_alarm(mut self: Pin<&mut Self>, event: FireEvent) {
        let mut disabled_once = false;
        if event.alarm_id >= 0 {
            let mut schedule = self.rust().schedule.lock().expect("planning verrouillé");
            if let Some(alarm) = schedule
                .alarms
                .iter_mut()
                .find(|alarm| alarm.id == event.alarm_id as u64)
            {
                // Une alarme sans jour ne doit sonner qu'une fois.
                if alarm.days == 0 && alarm.enabled {
                    alarm.enabled = false;
                    disabled_once = true;
                }
            }
        }

        let label = event.label.clone();
        self.as_mut().rust_mut().active_program = event.program;
        self.as_mut().rust_mut().active_label = label.clone();
        self.as_mut().set_ringing(true);
        self.as_mut()
            .set_ringing_time(QString::from(&timeutil::hhmm_now()));
        self.as_mut().set_ringing_label(QString::from(&label));

        let volume = self.rust().settings.volume;
        match self.as_mut().rust_mut().ensure_audio() {
            Ok(()) => {
                if let Some(audio) = self.as_mut().rust_mut().audio.as_mut() {
                    audio.start_alarm(event.program, volume, 0.0);
                }
                self.as_mut().set_status_text(QString::from(&format!(
                    "Alarme « {label} » : FluidSynth sonne."
                )));
            }
            Err(err) => {
                self.as_mut().set_status_text(QString::from(&format!(
                    "Alarme visuelle seulement : {err}"
                )));
            }
        }

        if disabled_once {
            self.as_mut().persist();
        }
    }

    fn persist(mut self: Pin<&mut Self>) {
        let (config, json) = {
            let schedule = self.rust().schedule.lock().expect("planning verrouillé");
            let config = ConfigFile {
                alarms: schedule.alarms.clone(),
                settings: self.rust().settings.clone(),
            };
            let json =
                serde_json::to_string(&schedule.alarms).unwrap_or_else(|_| "[]".to_string());
            (config, json)
        };

        let error = crate::storage::save(&config).err();
        self.as_mut().set_alarms_json(QString::from(&json));
        if let Some(err) = error {
            self.as_mut().set_status_text(QString::from(&err));
        }
    }
}
