//! Couche MIDI Android (JNI vers `com.qfluidsynthmobile.AndroidMidi`).
//!
//! Remplace ALSA / RawMIDI / sysfs par l'API Android :
//! - énumération et sessions via `android.media.midi.MidiManager` ;
//! - réception des notes dans un fil dédié (mêmes commandes que le moteur) ;
//! - CC122 / CC121 / CC123 par `MidiInputPort.send` ;
//! - fiche clavier depuis `MidiDeviceInfo` + `UsbDevice` + SysEx éventuel ;
//! - SoundFonts importés depuis une URI `content://` vers le stockage privé.

use crate::audio::{
    AudioCommand, CommandSender, KeyboardInfo, LocalControlTarget,
};
use crate::bridge::NoteState;
use jni::objects::{GlobalRef, JByteArray, JString, JValue};
use jni::sys::{jint, JNI_VERSION_1_6};
use jni::{JNIEnv, JavaVM};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, OnceLock};

const CLASS: &str = "com/qfluidsynthmobile/AndroidMidi";

static VM: OnceLock<JavaVM> = OnceLock::new();
/// Référence globale vers `com.qfluidsynthmobile.AndroidMidi`, capturée dans
/// `JNI_OnLoad` (thread Java de l'application, classloader applicatif).
/// Depuis nos threads natifs, `FindClass` par nom utilise le classloader
/// système et ne trouve pas la classe ; les appels passent donc par elle.
static CLASS_REF: OnceLock<GlobalRef> = OnceLock::new();

extern "C" {
    /// Défini dans app.cpp : passe le contexte Qt (QAndroidApplication) à
    /// AndroidMidi.setContext().
    fn qfluidsynth_mobile_android_set_context();
}

/// Appelé par le chargeur de bibliothèques Android : mémorise la JavaVM et
/// la référence globale vers AndroidMidi (les appels JNI des threads natifs
/// passent par elle). Le contexte ndk-context/Oboe est initialisé au
/// démarrage Qt, une fois le contexte Android disponible.
/// # Safety
/// Appelée par la machine virtuelle Java avec une JavaVM valide ; `raw_vm`
/// doit être le pointeur fourni par le chargeur JNI.
#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(
    raw_vm: *mut jni::sys::JavaVM,
    _reserved: *mut c_void,
) -> jint {
    let Ok(vm) = (unsafe { JavaVM::from_raw(raw_vm) }) else {
        return -1;
    };
    if let Ok(mut env) = vm.get_env() {
        if let Ok(class) = env.find_class(CLASS) {
            if let Ok(global) = env.new_global_ref(&class) {
                let _ = CLASS_REF.set(global);
            }
        } else {
            let _ = env.exception_clear();
        }
    }
    let _ = VM.set(vm);
    JNI_VERSION_1_6
}

/// Initialise le contexte Android pour JNI et pour ndk-context (requis par
/// Oboe/CPAL) : à appeler une fois l'activité Qt créée.
fn initialize_ndk_context() {
    use std::sync::Once;
    static INIT: Once = Once::new();
    let Some(vm) = VM.get() else { return };
    let Some(class) = CLASS_REF.get() else { return };
    let Ok(mut env) = vm.attach_current_thread() else { return };
    let Ok(value) = env.call_static_method(
        class,
        "context",
        "()Landroid/content/Context;",
        &[],
    ) else {
        return;
    };
    let Ok(obj) = value.l() else { return };
    if obj.is_null() {
        return;
    }
    let Ok(global) = env.new_global_ref(&obj) else { return };
    let context_ptr = global.as_raw() as *mut c_void;
    // Le contexte doit vivre aussi longtemps que le processus : on transfère
    // la référence globale à ndk-context.
    std::mem::forget(global);
    INIT.call_once(|| unsafe {
        ndk_context::initialize_android_context(
            vm.get_java_vm_pointer() as *mut c_void,
            context_ptr,
        );
    });
}

/// Prépare la couche Android au démarrage de l'interface : contexte Qt ->
/// Java, ndk-context pour Oboe, permissions runtime et notification.
pub fn prepare_android() {
    unsafe {
        qfluidsynth_mobile_android_set_context();
    }
    initialize_ndk_context();
    with_env(|env, class| {
        env.call_static_method(class, "startup", "()V", &[]).ok()?;
        Some(())
    });
}

/// Arrête le service de notification quand l'interface se ferme.
pub fn shutdown() {
    with_env(|env, class| {
        env.call_static_method(class, "shutdown", "()V", &[]).ok()?;
        Some(())
    });
}

fn with_env<T>(
    f: impl FnOnce(&mut JNIEnv<'_>, &'static GlobalRef) -> Option<T>,
) -> Option<T> {
    let vm = VM.get()?;
    let class = CLASS_REF.get()?;
    let mut guard = vm.attach_current_thread().ok()?;
    let result = f(&mut guard, class);
    // Une méthode Java peut lever une exception (classe introuvable, etc.) :
    // on la décrit puis on la vide, sinon la JVM fait mourir le thread.
    if guard.exception_check().unwrap_or(false) {
        let _ = guard.exception_describe();
        let _ = guard.exception_clear();
    }
    result
}

fn call_string(method: &str, sig: &str, args: &[JValue]) -> Option<String> {
    with_env(|env, class| {
        let value = env
            .call_static_method(class, method, sig, args)
            .ok()?;
        let obj = value.l().ok()?;
        if obj.is_null() {
            return None;
        }
        let text: JString = obj.into();
        let java_str = env.get_string(&text).ok()?;
        Some(String::from(java_str))
    })
}

/// Liste des entrées MIDI Android : `(android:<id>, libellé)`.
pub fn list_midi_inputs() -> Vec<(String, String)> {
    let Some(raw) = call_string("listInputs", "()Ljava/lang/String;", &[]) else {
        return Vec::new();
    };
    raw.lines()
        .filter_map(|line| {
            let (id, label) = line.split_once('\t')?;
            if id.is_empty() {
                return None;
            }
            Some((id.to_string(), label.to_string()))
        })
        .collect()
}

/// Aucun port RawMIDI distinct sur Android (tout passe par MidiManager).
pub fn list_rawmidi_ports() -> Vec<(String, String)> {
    Vec::new()
}

/// Android n'a pas d'annonces système accessibles simplement : on interroge
/// MidiManager à intervalle court et on lève `changed` dès que la liste change.
pub fn watch_device_changes(changed: Arc<AtomicBool>) {
    let mut previous = list_midi_inputs();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(400));
        let current = list_midi_inputs();
        if current != previous {
            previous = current;
            changed.store(true, Ordering::Relaxed);
        }
    }
}

fn target_label(port_id: &str) -> Result<String, String> {
    if !port_id.starts_with("android:") {
        return Err("Identifiant de clavier Android invalide".to_string());
    }
    let inputs = list_midi_inputs();
    inputs
        .iter()
        .find(|(id, _)| id == port_id)
        .map(|(_, label)| label.clone())
        .ok_or_else(|| "Clavier Android introuvable (débranché ?)".to_string())
}

pub fn resolve_local_control_target(port_id: &str) -> Result<LocalControlTarget, String> {
    let label = target_label(port_id)?;
    Ok(LocalControlTarget::Raw {
        hw: port_id.to_string(),
        label,
    })
}

pub fn seq_port_for_raw(_hw: &str) -> Option<String> {
    None
}

pub fn describe_yamaha_port() -> String {
    let inputs = list_midi_inputs();
    if inputs.is_empty() {
        return "Aucun clavier MIDI détecté (Android MidiManager) — branchez le clavier USB puis Rafraîchir.".to_string();
    }
    let labels: Vec<&str> = inputs.iter().map(|(_, label)| label.as_str()).collect();
    format!(
        "Claviers MIDI détectés : {} — sélectionnez votre clavier dans la liste.",
        labels.join(" ; ")
    )
}

fn device_id(port_id: &str) -> &str {
    port_id.strip_prefix("android:").unwrap_or(port_id)
}

/// Envoie un octet CC au clavier via une session temporaire.
pub fn send_control_change(port_id: &str, param: u8, value: u8) -> Result<String, String> {
    let label = target_label(port_id)?;
    let bytes = [0xB0u8, param & 0x7F, value & 0x7F];
    let device = device_id(port_id).to_string();
    let sent = with_env(|env, class| {
        let id = env.new_string(&device).ok()?;
        let array = env.byte_array_from_slice(&bytes).ok()?;
        let value = env
            .call_static_method(
                class,
                "sendToDevice",
                "(Ljava/lang/String;[B)Z",
                &[JValue::Object(&id), JValue::Object(&array)],
            )
            .ok()?;
        value.z().ok()
    })
    .unwrap_or(false);
    if sent {
        Ok(format!(
            "CC{param} = {value} envoyé à {label} (B0 {:02X} {:02X}) via MIDI Android",
            param, value
        ))
    } else {
        Err(format!("CC{param} non envoyé à {label} : échec de l'envoi MIDI Android"))
    }
}

pub fn send_local_control(port_id: &str, enabled: bool) -> Result<String, String> {
    let value: u8 = if enabled { 0x7F } else { 0x00 };
    send_control_change(port_id, 122, value)
}

/// Lecteur complet : garde les deux octets de données pour chaque message.
struct MidiReader {
    status: u8,
    data: [u8; 2],
    count: usize,
    in_sysex: bool,
}

impl MidiReader {
    fn new() -> Self {
        Self {
            status: 0,
            data: [0; 2],
            count: 0,
            in_sysex: false,
        }
    }

    fn feed(&mut self, bytes: &[u8], mut emit: impl FnMut(u8, u8, u8, u8)) {
        for &byte in bytes {
            if byte >= 0xF8 {
                continue;
            }
            if self.in_sysex {
                if byte == 0xF7 {
                    self.in_sysex = false;
                }
                continue;
            }
            if byte == 0xF0 {
                self.in_sysex = true;
                self.status = 0;
                self.count = 0;
                continue;
            }
            if (0xF1..=0xF6).contains(&byte) {
                self.status = 0;
                self.count = 0;
                continue;
            }
            if (0x80..=0xEF).contains(&byte) {
                self.status = byte;
                self.count = 0;
                continue;
            }
            if self.status == 0 {
                continue;
            }
            let kind = self.status & 0xF0;
            let needed = if kind == 0xC0 || kind == 0xD0 { 1 } else { 2 };
            self.data[self.count] = byte;
            self.count += 1;
            if self.count >= needed {
                let channel = self.status & 0x0F;
                let first = self.data[0];
                let second = if needed == 2 { self.data[1] } else { 0 };
                emit(kind, channel, first, second);
                self.count = 0;
            }
        }
    }
}

fn close_handle(handle: i32) {
    with_env(|env, class| {
        env.call_static_method(class, "close", "(I)V", &[JValue::Int(handle)])
            .ok()?;
        Some(())
    });
}

fn poll_handle(handle: i32) -> Option<Vec<u8>> {
    with_env(|env, class| {
        let value = env
            .call_static_method(class, "poll", "(I)[B", &[JValue::Int(handle)])
            .ok()?;
        let obj = value.l().ok()?;
        if obj.is_null() {
            return None;
        }
        let array: JByteArray = obj.into();
        env.convert_byte_array(&array).ok()
    })
}

/// Ouvre le clavier via MidiManager et lance le fil de lecture ; `None` si
/// l'ouverture échoue.
pub(crate) fn spawn_midi_reader(
    id: String,
    stop: Arc<AtomicBool>,
    producer: CommandSender,
    held: Arc<NoteState>,
    held_bank: Arc<AtomicU16>,
) -> Option<std::thread::JoinHandle<()>> {
    let device = device_id(&id).to_string();
    let handle = with_env(|env, class| {
        let id_str = env.new_string(&device).ok()?;
        let value = env
            .call_static_method(
                class,
                "open",
                "(Ljava/lang/String;)I",
                &[JValue::Object(&id_str)],
            )
            .ok()?;
        value.i().ok()
    })?;
    if handle <= 0 {
        return None;
    }
    let handle = std::thread::spawn(move || {
        let mut reader = MidiReader::new();
        while !stop.load(Ordering::Relaxed) {
            let Some(chunk) = poll_handle(handle) else {
                std::thread::sleep(std::time::Duration::from_millis(5));
                continue;
            };
            reader.feed(&chunk, |kind, channel, first, second| match kind {
                0x80 => {
                    held.release(first);
                    producer.push(AudioCommand::MidiNoteOff {
                        channel,
                        note: first,
                    });
                }
                0x90 => {
                    if second == 0 {
                        held.release(first);
                        producer.push(AudioCommand::MidiNoteOff {
                            channel,
                            note: first,
                        });
                    } else {
                        held.press(first);
                        producer.push(AudioCommand::MidiNoteOn {
                            channel,
                            note: first,
                            velocity: second,
                        });
                    }
                }
                0xC0 => {
                    let bank = if channel == 0 {
                        held_bank.load(Ordering::Relaxed)
                    } else {
                        0
                    };
                    producer.push(AudioCommand::MidiProgramChange {
                        channel,
                        bank,
                        program: first,
                    });
                }
                0xB0 => {
                    if first == 64 {
                        held.set_pedal(second);
                        producer.push(AudioCommand::MidiControlChange {
                            channel,
                            param: 64,
                            value: second,
                        });
                    } else if first == 120 || first == 123 {
                        held.clear();
                        producer.push(AudioCommand::MidiAllNotesOff);
                    }
                }
                _ => {}
            });
        }
        close_handle(handle);
    });
    Some(handle)
}

fn si_value(value: &serde_json::Value, key: &str) -> String {
    value
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

/// Fiche clavier : MidiDeviceInfo + UsbDevice (JSON Java) + Device Inquiry
/// SysEx Yamaha si le clavier répond. Le nombre de touches n'est pas exposé
/// par Android : il reste vide sans réponse SysEx vérifiée.
pub fn keyboard_info(port_id: &str) -> KeyboardInfo {
    let mut info = KeyboardInfo::default();
    let inputs = list_midi_inputs();
    if let Some((id, label)) = inputs.iter().find(|(id, _)| id == port_id) {
        info.id_label = id.clone();
        info.name = label.clone();
    } else {
        info.id_label = port_id.to_string();
        info.name = "Clavier MIDI".to_string();
    }

    let device = device_id(port_id).to_string();
    let json_text = with_env(|env, class| {
        let id = env.new_string(&device).ok()?;
        let value = env
            .call_static_method(
                class,
                "deviceJson",
                "(Ljava/lang/String;)Ljava/lang/String;",
                &[JValue::Object(&id)],
            )
            .ok()?;
        let obj = value.l().ok()?;
        if obj.is_null() {
            return None;
        }
        let text: JString = obj.into();
        let s = env.get_string(&text).ok()?;
        Some(String::from(s))
    })
    .unwrap_or_default();
    let details: serde_json::Value =
        serde_json::from_str(&json_text).unwrap_or(serde_json::Value::Null);

    let manufacturer = si_value(&details, "manufacturer");
    let product = si_value(&details, "product");
    let version = si_value(&details, "version");
    let transport = si_value(&details, "transport");
    let usb_device_name = si_value(&details, "usbDeviceName");
    let usb_manufacturer = si_value(&details, "usbManufacturer");
    let usb_product = si_value(&details, "usbProduct");
    let usb_serial = si_value(&details, "usbSerial");
    let usb_id = si_value(&details, "usbId");
    let serial_number = details
        .get("serialNumber")
        .and_then(|v| v.as_i64())
        .unwrap_or(-1);
    let input_ports = details
        .get("inputPorts")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let output_ports = details
        .get("outputPorts")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    info.transport_label = if transport.is_empty() {
        "Android MidiManager".to_string()
    } else {
        format!("{transport} (Android MIDI)")
    };
    info.usb_manufacturer = if !manufacturer.is_empty() {
        manufacturer.clone()
    } else {
        usb_manufacturer
    };
    info.usb_product = if !product.is_empty() {
        product.clone()
    } else if !usb_product.is_empty() {
        usb_product
    } else {
        info.name.clone()
    };
    info.usb_id = usb_id;
    info.usb_serial = if !usb_serial.is_empty() {
        usb_serial
    } else if serial_number >= 0 {
        serial_number.to_string()
    } else {
        String::new()
    };
    info.usb_version = version;
    info.usb_speed = "Non exposé par Android (USB natif non détaillé)".to_string();
    info.usb_bus = if usb_device_name.is_empty() {
        "Bus USB géré par Android".to_string()
    } else {
        format!("Périphérique USB {usb_device_name}")
    };
    info.usb_interfaces = format!(
        "MIDI (ports clavier : {} entrée, {} sortie)",
        input_ports, output_ports
    );
    info.midi_card = if transport.is_empty() {
        "Android MidiManager".to_string()
    } else {
        format!("Android MidiManager — {transport}")
    };
    info.midi_rawmidi = if usb_device_name.is_empty() {
        "Non exposé par Android".to_string()
    } else {
        usb_device_name
    };
    let identity = format!("{} {}", manufacturer, product).trim().to_string();
    info.midi_seq_client = if identity.is_empty() {
        "Android MidiManager".to_string()
    } else {
        identity
    };
    info.midi_seq_port = format!(
        "ports clavier : {} entrée (envoi), {} sortie (réception)",
        input_ports, output_ports
    );

    // Device Inquiry Yamaha : bref aller-retour SysEx, réponse facultative.
    if let Some(reply) = sysex_query(&device, &[0xF0, 0x43, 0x10, 0x7D, 0x00, 0x00, 0x00, 0x7D, 0xF7], 700) {
        if let Some(parsed) = crate::audio::parse_yamaha_inquiry(&reply) {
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
        if let Some(pos) = info.name.to_lowercase().find("yamaha") {
            let rest = info.name[pos + 6..].trim_start_matches([' ', '-', ':']);
            let model: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect();
            if !model.is_empty() {
                info.model = format!("Yamaha {model}");
            }
        }
    }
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

fn sysex_query(device: &str, request: &[u8], timeout_ms: i32) -> Option<Vec<u8>> {
    with_env(|env, class| {
        let id = env.new_string(device).ok()?;
        let array = env.byte_array_from_slice(request).ok()?;
        let value = env
            .call_static_method(
                class,
                "sysexQuery",
                "(Ljava/lang/String;[BI)[B",
                &[
                    JValue::Object(&id),
                    JValue::Object(&array),
                    JValue::Int(timeout_ms),
                ],
            )
            .ok()?;
        let obj = value.l().ok()?;
        if obj.is_null() {
            return None;
        }
        let array: JByteArray = obj.into();
        env.convert_byte_array(&array).ok()
    })
}

/// Dossier privé de l'application (config.json, soundfonts/). Repli hors
/// Android (vérification de compilation sur hôte) sur un dossier temporaire.
pub fn files_dir() -> std::path::PathBuf {
    if let Some(dir) = call_string("filesDir", "()Ljava/lang/String;", &[]) {
        if !dir.is_empty() {
            return std::path::PathBuf::from(dir);
        }
    }
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return std::path::PathBuf::from(dir).join("qfluidsynth-mobile");
    }
    std::env::temp_dir().join("qfluidsynth-mobile-android")
}

/// Convertit une URI `content://` choisie dans le sélecteur en fichier local.
pub fn import_content_uri(raw: &str) -> Result<String, String> {
    let called = with_env(|env, class| {
        let text = env.new_string(raw).ok()?;
        let value = env
            .call_static_method(
                class,
                "importContentUri",
                "(Ljava/lang/String;)Ljava/lang/String;",
                &[JValue::Object(&text)],
            )
            .ok()?;
        let obj = value.l().ok()?;
        if obj.is_null() {
            return None;
        }
        let text: JString = obj.into();
        let s = env.get_string(&text).ok()?;
        Some(String::from(s))
    });
    match called {
        Some(path) if !path.is_empty() => Ok(path),
        _ => Err("Impossible de lire le SoundFont choisi (accès au fichier refusé)".to_string()),
    }
}
