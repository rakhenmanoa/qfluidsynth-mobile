//! Synthèse FluidSynth : alarmes, clavier MIDI et sortie CPAL.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use ringbuf::traits::{Consumer, Producer, Split};
use ringbuf::{HeapProd, HeapRb};
use std::ffi::CString;
use std::os::raw::{c_char, c_double, c_float, c_int, c_void};
use std::path::Path;
use std::sync::{Arc, Mutex};

const BASE_KEY: u8 = 72;
const TICK_SECONDS: f32 = 0.22;
const NOTE_SECONDS: f32 = 0.15;
const NOTE_VELOCITY: c_int = 104;

const MOTIF: [i8; 16] = [
    0, 12, 7, 12, 15, 12, 7, 12, 0, 12, 7, 12, 19, 15, 12, 7,
];

#[derive(Clone, Copy)]
pub enum AudioCommand {
    StartAlarm {
        program: u8,
        volume: f32,
        seconds: f32,
    },
    StopAlarm,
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
        program: u8,
    },
    MidiAllNotesOff,
    SetActiveSoundfont(usize),
    SetGain(f32),
}

#[repr(C)]
struct FluidSettings {
    _private: [u8; 0],
}
#[repr(C)]
struct FluidSynth {
    _private: [u8; 0],
}

extern "C" {
    fn new_fluid_settings() -> *mut FluidSettings;
    fn delete_fluid_settings(settings: *mut FluidSettings);
    fn fluid_settings_setnum(settings: *mut FluidSettings, name: *const c_char, value: c_double) -> c_int;
    fn fluid_settings_setint(settings: *mut FluidSettings, name: *const c_char, value: c_int) -> c_int;
    fn new_fluid_synth(settings: *mut FluidSettings) -> *mut FluidSynth;
    fn delete_fluid_synth(synth: *mut FluidSynth);
    fn fluid_synth_sfload(synth: *mut FluidSynth, filename: *const c_char, reset_presets: c_int) -> c_int;
    fn fluid_synth_program_select(synth: *mut FluidSynth, chan: c_int, sfont_id: c_int, bank_num: c_int, preset_num: c_int) -> c_int;
    fn fluid_synth_noteon(synth: *mut FluidSynth, chan: c_int, key: c_int, vel: c_int) -> c_int;
    fn fluid_synth_noteoff(synth: *mut FluidSynth, chan: c_int, key: c_int) -> c_int;
    fn fluid_synth_all_sounds_off(synth: *mut FluidSynth, chan: c_int) -> c_int;
    fn fluid_synth_set_gain(synth: *mut FluidSynth, gain: c_float);
    fn fluid_synth_write_s16(synth: *mut FluidSynth, len: c_int, lout: *mut c_void, loff: c_int, lincr: c_int, rout: *mut c_void, roff: c_int, rincr: c_int) -> c_int;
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

fn create_fluid(soundfonts: &[String], active: usize, sample_rate: u32) -> Result<Fluid, String> {
    if soundfonts.is_empty() {
        return Err("Aucun SoundFont chargé".to_string());
    }
    unsafe {
        let settings = new_fluid_settings();
        if settings.is_null() {
            return Err("FluidSynth n'a pas pu créer ses réglages".to_string());
        }
        set_num(settings, "synth.sample-rate", sample_rate as f64);
        set_num(settings, "synth.gain", 0.8);
        set_int(settings, "synth.polyphony", 64);
        set_int(settings, "synth.reverb.active", 0);
        set_int(settings, "synth.chorus.active", 0);

        let synth = new_fluid_synth(settings);
        if synth.is_null() {
            delete_fluid_settings(settings);
            return Err("FluidSynth n'a pas pu être initialisé".to_string());
        }

        let mut ids = Vec::with_capacity(soundfonts.len());
        for path in soundfonts {
            if !Path::new(path).is_file() {
                ids.push(-1);
                continue;
            }
            let cpath = CString::new(path.as_str()).map_err(|_| "Chemin invalide".to_string())?;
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
    create_fluid(&[path.to_string()], 0, 48_000).map(|_| ())
}

pub fn list_output_devices() -> Vec<String> {
    let host = cpal::default_host();
    host.output_devices().map(|mut it| it.map(|d| d.name().unwrap_or_default()).collect()).unwrap_or_default()
}

pub fn list_midi_inputs() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let seq = match alsa::seq::Seq::open(None, None, true) {
        Ok(s) => s,
        Err(_) => return out,
    };
    let _ = seq.set_client_name(std::ffi::CStr::from_bytes_with_nul(b"synth-alarm\0").unwrap());
    for client in alsa::seq::ClientIter::new(&seq) {
        let cid = client.get_client();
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

struct Player {
    fluid: Fluid,
    channel_program: [u8; 16],
    active_sfont: usize,
    gain: f32,
    sample_rate: u32,

    // Alarm sequencer
    playing_alarm: bool,
    frames_left: Option<u64>,
    frames_to_tick: u32,
    note_frames_left: u32,
    active_key: Option<u8>,
    step: usize,
}

impl Player {
    fn new(fluid: Fluid, sample_rate: u32, gain: f32) -> Self {
        let active = fluid.active;
        Self {
            fluid,
            channel_program: [0; 16],
            active_sfont: active,
            gain,
            sample_rate,
            playing_alarm: false,
            frames_left: None,
            frames_to_tick: 0,
            note_frames_left: 0,
            active_key: None,
            step: 0,
        }
    }

    fn tick_interval(&self) -> u32 {
        (self.sample_rate as f32 * TICK_SECONDS).round().max(1.0) as u32
    }
    fn note_interval(&self) -> u32 {
        (self.sample_rate as f32 * NOTE_SECONDS).round().max(1.0) as u32
    }

    fn select_program(&self, channel: u8, program: u8) {
        let sfont = self.fluid.sfont_ids.get(self.active_sfont).copied().unwrap_or(-1);
        if sfont < 0 { return; }
        unsafe {
            fluid_synth_program_select(self.fluid.synth, channel as c_int, sfont, 0, program as c_int);
        }
    }

    fn apply_gain(&self) {
        unsafe { fluid_synth_set_gain(self.fluid.synth, 0.8 * self.gain); }
    }

    fn stop_alarm(&mut self) {
        if let Some(key) = self.active_key.take() {
            unsafe { fluid_synth_noteoff(self.fluid.synth, 0, key as c_int); }
        }
        unsafe { fluid_synth_all_sounds_off(self.fluid.synth, 0); }
        self.apply_gain();
        self.playing_alarm = false;
        self.frames_left = None;
        self.note_frames_left = 0;
        self.frames_to_tick = 0;
        self.step = 0;
    }

    fn start_alarm(&mut self, program: u8, volume: f32, seconds: f32) {
        self.stop_alarm();
        self.select_program(0, program);
        self.apply_gain();
        // volume scales gain temporarily via synth gain
        unsafe { fluid_synth_set_gain(self.fluid.synth, 0.8 * self.gain * volume.clamp(0.0, 1.0).max(0.01)); }
        self.playing_alarm = true;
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
            AudioCommand::StartAlarm { program, volume, seconds } => self.start_alarm(program, volume, seconds),
            AudioCommand::StopAlarm => self.stop_alarm(),
            AudioCommand::MidiNoteOn { channel, note, velocity } => {
                if velocity == 0 {
                    unsafe { fluid_synth_noteoff(self.fluid.synth, channel as c_int, note as c_int); }
                } else {
                    self.select_program(channel, self.channel_program[channel as usize]);
                    unsafe { fluid_synth_noteon(self.fluid.synth, channel as c_int, note as c_int, velocity as c_int); }
                }
            }
            AudioCommand::MidiNoteOff { channel, note } => {
                unsafe { fluid_synth_noteoff(self.fluid.synth, channel as c_int, note as c_int); }
            }
            AudioCommand::MidiProgramChange { channel, program } => {
                self.channel_program[channel as usize] = program;
                self.select_program(channel, program);
            }
            AudioCommand::MidiAllNotesOff => {
                for ch in 0..16u8 {
                    unsafe { fluid_synth_all_sounds_off(self.fluid.synth, ch as c_int); }
                }
            }
            AudioCommand::SetActiveSoundfont(index) => {
                if index < self.fluid.sfont_ids.len() && self.fluid.sfont_ids[index] >= 0 {
                    self.active_sfont = index;
                    self.fluid.active = index;
                    for ch in 0..16u8 {
                        self.select_program(ch, self.channel_program[ch as usize]);
                    }
                }
            }
            AudioCommand::SetGain(gain) => {
                self.gain = gain.clamp(0.0, 2.0);
                self.apply_gain();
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
        let offset = MOTIF[self.step % MOTIF.len()];
        let key = (BASE_KEY as i16 + offset as i16).clamp(0, 127) as u8;
        unsafe { fluid_synth_noteon(self.fluid.synth, 0, key as c_int, NOTE_VELOCITY); }
        self.active_key = Some(key);
        self.note_frames_left = self.note_interval();
        self.step = self.step.wrapping_add(1);
    }

    fn advance(&mut self, frames: u32) {
        if !self.playing_alarm { return; }
        if let Some(left) = self.frames_left {
            if left <= frames as u64 {
                self.stop_alarm();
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

    fn render(&mut self, frames: usize, left: &mut [i16], right: &mut [i16]) {
        unsafe {
            fluid_synth_write_s16(
                self.fluid.synth,
                frames as c_int,
                left.as_mut_ptr() as *mut c_void,
                0,
                1,
                right.as_mut_ptr() as *mut c_void,
                0,
                1,
            );
        }
    }
}

pub struct SynthAudio {
    _stream: Stream,
    pub producer: Arc<Mutex<HeapProd<AudioCommand>>>,
    pub soundfonts: Vec<String>,
    pub active: usize,
    pub output_device: String,
    pub gain: f32,
}

impl SynthAudio {
    pub fn new(soundfonts: &[String], active: usize, output_device: &str, gain: f32) -> Result<Self, String> {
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
        let config: StreamConfig = supported.into();
        let channels = config.channels.max(1) as usize;
        let sample_rate = config.sample_rate.0.max(8_000);

        if !matches!(sample_format, SampleFormat::F32 | SampleFormat::I16 | SampleFormat::U16) {
            return Err(format!("Format audio non supporté: {sample_format:?}"));
        }

        let fluid = create_fluid(soundfonts, active, sample_rate)?;
        let active = fluid.active;
        let player = Player::new(fluid, sample_rate, gain);
        let rb = HeapRb::<AudioCommand>::new(512);
        let (producer, mut consumer) = rb.split();
        let producer = Arc::new(Mutex::new(producer));

        let mut player = player;
        let err_fn = |err| eprintln!("Erreur du flux audio de sortie: {err}");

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
                        if left.len() < frames { left.resize(frames, 0); right.resize(frames, 0); }
                        player.advance(frames as u32);
                        player.render(frames, &mut left, &mut right);
                        for (index, frame) in data.chunks_exact_mut(channels).enumerate() {
                            let value = $convert(left[index], right[index]);
                            frame.fill(value);
                        }
                    },
                    err_fn,
                    None,
                )
            }};
        }

        let stream = match sample_format {
            SampleFormat::F32 => build!(f32, |l: i16, r: i16| (l as f32 + r as f32) * 0.5 / i16::MAX as f32),
            SampleFormat::I16 => build!(i16, |l: i16, r: i16| ((l as i32 + r as i32) / 2) as i16),
            SampleFormat::U16 => build!(u16, |l: i16, r: i16| {
                let mixed = (l as i32 + r as i32) / 2;
                (mixed + i16::MAX as i32) as u16
            }),
            _ => unreachable!("format vérifié plus haut"),
        }
        .map_err(|e| format!("Impossible d'ouvrir la sortie audio: {e}"))?;

        stream.play().map_err(|e| format!("Impossible de démarrer la sortie audio: {e}"))?;

        Ok(Self {
            _stream: stream,
            producer,
            soundfonts: soundfonts.to_vec(),
            active,
            output_device: output_device.to_string(),
            gain,
        })
    }

    pub fn start_alarm(&self, program: u8, volume: f32, seconds: f32) {
        if let Ok(mut p) = self.producer.lock() {
            let _ = p.try_push(AudioCommand::StartAlarm { program, volume, seconds });
        }
    }
    pub fn stop_alarm(&self) {
        if let Ok(mut p) = self.producer.lock() {
            let _ = p.try_push(AudioCommand::StopAlarm);
        }
    }
    pub fn midi_note_on(&self, channel: u8, note: u8, velocity: u8) {
        if let Ok(mut p) = self.producer.lock() {
            let _ = p.try_push(AudioCommand::MidiNoteOn { channel, note, velocity });
        }
    }
    pub fn midi_note_off(&self, channel: u8, note: u8) {
        if let Ok(mut p) = self.producer.lock() {
            let _ = p.try_push(AudioCommand::MidiNoteOff { channel, note });
        }
    }
    pub fn midi_program_change(&self, channel: u8, program: u8) {
        if let Ok(mut p) = self.producer.lock() {
            let _ = p.try_push(AudioCommand::MidiProgramChange { channel, program });
        }
    }
    pub fn midi_all_notes_off(&self) {
        if let Ok(mut p) = self.producer.lock() {
            let _ = p.try_push(AudioCommand::MidiAllNotesOff);
        }
    }
    pub fn set_active_soundfont(&self, index: usize) {
        if let Ok(mut p) = self.producer.lock() {
            let _ = p.try_push(AudioCommand::SetActiveSoundfont(index));
        }
    }
    pub fn set_gain(&self, gain: f32) {
        if let Ok(mut p) = self.producer.lock() {
            let _ = p.try_push(AudioCommand::SetGain(gain));
        }
    }
}

pub fn send_local_control(port_id: &str, enabled: bool) -> Result<(), String> {
    let parts: Vec<&str> = port_id.split(':').collect();
    if parts.len() != 2 {
        return Err("Identifiant de port MIDI invalide".to_string());
    }
    let client_id: i32 = parts[0].parse().map_err(|_| "Client MIDI invalide".to_string())?;

    let seq = alsa::seq::Seq::open(None, Some(alsa::Direction::Playback), true)
        .map_err(|e| format!("Impossible d'ouvrir le séquenceur ALSA : {e}"))?;
    let _ = seq.set_client_name(std::ffi::CStr::from_bytes_with_nul(b"qfluidsynth-mobile\0").unwrap());

    // Cherche un port d'entrée (writable) sur le même client.
    let mut target_port: i32 = parts[1].parse().unwrap_or(-1);
    let mut found = false;
    for port in alsa::seq::PortIter::new(&seq, client_id) {
        let caps = port.get_capability();
        if caps.contains(alsa::seq::PortCap::WRITE) {
            target_port = port.get_port();
            found = true;
            break;
        }
    }
    if target_port < 0 {
        return Err("Port MIDI d'entrée introuvable".to_string());
    }

    let our_port = seq
        .create_simple_port(
            std::ffi::CStr::from_bytes_with_nul(b"qfluidsynth-mobile out\0").unwrap(),
            alsa::seq::PortCap::READ | alsa::seq::PortCap::SUBS_READ,
            alsa::seq::PortType::MIDI_GENERIC,
        )
        .map_err(|e| format!("Impossible de créer le port de sortie : {e}"))?;

    let value = if enabled { 127 } else { 0 };
    let mut ev = alsa::seq::Event::new(
        alsa::seq::EventType::Controller,
        &alsa::seq::EvCtrl {
            channel: 0,
            param: 122,
            value,
        },
    );
    ev.set_source(our_port);
    ev.set_dest(alsa::seq::Addr {
        client: client_id,
        port: target_port,
    });
    ev.set_direct();
    seq
        .event_output_direct(&mut ev)
        .map_err(|e| format!("Échec de l'envoi MIDI : {e}"))?;
    let _ = seq.drain_output();
    let _ = found;
    Ok(())
}
