//! Interface en ligne de commande.
//!
//! Sans argument, l'application démarre son interface graphique. Avec un
//! argument, la commande s'exécute ici et le programme rend la main : c'est le
//! même fichier de configuration qui est lu et écrit, donc les réglages faits
//! en ligne de commande se retrouvent dans l'interface (et inversement).

use crate::audio::{
    self, AudioConfig, EngineOptions, FxPreset, SynthAudio, SynthFxOptions, FX_PRESETS,
};
use crate::storage::{self, Settings};

const HELP: &str = "\
qfluidsynth-mobile — synthétiseur pour clavier MIDI USB

Sans argument, l'interface graphique démarre. Avec un argument, la commande
s'exécute sur la configuration enregistrée puis l'application se termine.

AFFICHAGE
  -h, --help            cette aide
  -v, --version         version de l'application et chemin de la configuration
  -s, --status          état courant : SoundFont, clavier, sortie, latence, effets
  -l, --list            entrées MIDI, sorties audio et SoundFonts disponibles

RÉGLAGES (enregistrés immédiatement)
      --gain N              gain FluidSynth (0 à 10)
      --sample-rate HZ      fréquence d'échantillonnage (8000 à 192000)
      --buffer N            tampon en échantillons (16 à 4096 ; petit = plus réactif)
      --interp N            interpolation : 0 aucune, 1 linéaire, 4 (4e ordre), 7 (7e ordre)
      --cores N             threads de rendu FluidSynth (1 à 16)
      --program N           instrument General MIDI du canal 0 (0 à 127)
      --bank N              banque sf2 du canal 0 : 0 mélodique, 9 rythmes,
                            128 batterie/effets sonores (défaut 0)
      --midi-input ID|NOM   clavier : identifiant de --list, ou partie du nom
      --output NOM          sortie audio (vide = sortie par défaut)
      --soundfont CHEMIN    ajoute et active un SoundFont .sf2
      --local-control on|off  envoie le CC122 au clavier sélectionné
      --restore-keyboard    renvoie Local On et réinitialise les contrôleurs du
                            clavier (clavier redevenu muet)
      --fx-preset NOM       préréglage d'effets (Sec, Hall, Chorus large)

ESSAI
      --test-tone [SECONDES]  joue l'instrument courant puis quitte (défaut 3 s)

DIAGNOSTIC
      --doctor              vérifie configuration, SoundFont, sortie audio et
                            clavier (lecture seule, aucun message envoyé) ;
                            sort en erreur si un maillon ne répond pas

EXEMPLES
  qfluidsynth-mobile                       lance l'interface
  qfluidsynth-mobile --status              montre la configuration actuelle
  qfluidsynth-mobile --list                quels claviers sont branchés ?
  qfluidsynth-mobile --midi-input Yamaha --local-control off
  qfluidsynth-mobile --buffer 256 --sample-rate 44100
  qfluidsynth-mobile --program 40 --test-tone 2
  qfluidsynth-mobile --restore-keyboard    clavier redevenu muet
  qfluidsynth-mobile --doctor              où est la panne ?
";

/// `Some(code)` : la commande a été traitée, le programme doit se terminer.
/// `None` : aucune option, l'interface graphique doit démarrer.
pub fn run() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return None;
    }

    // Les options d'affichage rendent la main tout de suite.
    // Une seule passe pour -h/--help et -v/--version (aide prioritaire si
    // les deux sont présents, comme avant).
    let mut show_version = false;
    for arg in &args {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return Some(0);
            }
            "-v" | "--version" => show_version = true,
            _ => {}
        }
    }
    if show_version {
        println!("qfluidsynth-mobile {}", env!("CARGO_PKG_VERSION"));
        println!("configuration : {}", storage::config_path().display());
        return Some(0);
    }

    let mut config = storage::load();
    let mut changed = false;
    let mut tone: Option<f32> = None;
    let mut doctor = false;
    // Envois CC122 différés : ils ne partent qu'après la sauvegarde de la
    // configuration (E17), pour ne jamais envoyer un état non persisté.
    let mut pending_local_control: Option<bool> = None;
    let mut pending_restore = false;
    let mut index = 0;

    while index < args.len() {
        let arg = args[index].clone();
        let result = match arg.as_str() {
            "-s" | "--status" => {
                print!("{}", render_status(&config.settings));
                return Some(0);
            }
            "-l" | "--list" => {
                print!("{}", render_list(&config.settings));
                return Some(0);
            }
            "--gain" => value(&args, &mut index).and_then(|value| {
                let gain = parse_number::<f32>(value, "--gain")?;
                if !gain.is_finite() || gain < 0.0 {
                    return Err("le gain doit être un nombre positif".to_string());
                }
                config.settings.gain = gain.min(audio::MAX_GAIN);
                changed = true;
                Ok(())
            }),
            "--sample-rate" => value(&args, &mut index).and_then(|value| {
                let hz = parse_number::<u32>(value, "--sample-rate")?;
                let clamped = AudioConfig {
                    sample_rate: hz,
                    buffer_frames: config.settings.buffer_frames,
                }
                .clamped();
                config.settings.sample_rate = clamped.sample_rate;
                changed = true;
                Ok(())
            }),
            "--buffer" => value(&args, &mut index).and_then(|value| {
                let frames = parse_number::<u32>(value, "--buffer")?;
                let clamped = AudioConfig {
                    sample_rate: config.settings.sample_rate,
                    buffer_frames: frames,
                }
                .clamped();
                config.settings.buffer_frames = clamped.buffer_frames;
                changed = true;
                Ok(())
            }),
            "--interp" => value(&args, &mut index).and_then(|value| {
                let method = parse_number::<i32>(value, "--interp")?;
                if !matches!(method, 0 | 1 | 4 | 7) {
                    return Err("interpolation attendue : 0, 1, 4 ou 7".to_string());
                }
                config.settings.interp_method = method;
                changed = true;
                Ok(())
            }),
            "--cores" => value(&args, &mut index).and_then(|value| {
                let cores = parse_number::<i32>(value, "--cores")?;
                let engine = EngineOptions {
                    interp_method: config.settings.interp_method,
                    cpu_cores: cores,
                }
                .clamped();
                config.settings.cpu_cores = engine.cpu_cores;
                changed = true;
                Ok(())
            }),
            "--program" => value(&args, &mut index).and_then(|value| {
                let program = parse_number::<u8>(value, "--program")?;
                if program > 127 {
                    return Err("programme MIDI attendu entre 0 et 127".to_string());
                }
                config.settings.program = program;
                changed = true;
                Ok(())
            }),
            "--bank" => value(&args, &mut index).and_then(|value| {
                let bank = parse_number::<u16>(value, "--bank")?;
                // Banques SF2 réelles de l'usage (mélodique/rythmes/batterie)
                // bornées au bank-select MIDI 14 bits : au-delà, le preset
                // ne peut pas exister et l'erreur serait silencieuse.
                if bank > 0x3FFF {
                    return Err("banque attendue entre 0 et 16383".to_string());
                }
                config.settings.bank = bank;
                changed = true;
                Ok(())
            }),
            "--midi-input" => value(&args, &mut index).and_then(|value| {
                let inputs = audio::list_midi_inputs();
                match match_input(&inputs, value) {
                    Some((id, label)) => {
                        config.settings.midi_input = id.clone();
                        config.settings.midi_input_label = label.clone();
                        changed = true;
                        println!("Clavier sélectionné : {label} [{id}]");
                        Ok(())
                    }
                    None => Err(format!(
                        "aucun clavier ne correspond à « {value} » (voir --list)"
                    )),
                }
            }),
            "--output" => value(&args, &mut index).map(|value| {
                let name = if value == "default" { "" } else { value };
                config.settings.output_device = name.to_string();
                changed = true;
            }),
            "--soundfont" => value(&args, &mut index).and_then(|value| {
                storage::validate_soundfont(value)?;
                if !config.settings.soundfonts.iter().any(|path| path == value) {
                    config.settings.soundfonts.push(value.to_string());
                }
                config.settings.active_soundfont = config
                    .settings
                    .soundfonts
                    .iter()
                    .position(|path| path == value)
                    .unwrap_or(0);
                config.settings.soundfont = value.to_string();
                changed = true;
                Ok(())
            }),
            "--local-control" => value(&args, &mut index).and_then(|value| {
                let enabled = match value.to_lowercase().as_str() {
                    "on" | "1" | "true" | "oui" => true,
                    "off" | "0" | "false" | "non" => false,
                    _ => return Err("--local-control attend on ou off".to_string()),
                };
                config.settings.local_control = enabled;
                changed = true;
                pending_local_control = Some(enabled);
                Ok(())
            }),
            "--restore-keyboard" => {
                let port = config.settings.midi_input.clone();
                if port.is_empty() {
                    Err("aucun clavier sélectionné : --midi-input d'abord (voir --list)".to_string())
                } else {
                    config.settings.local_control = true;
                    changed = true;
                    pending_restore = true;
                    Ok(())
                }
            }
            "--fx-preset" => value(&args, &mut index).and_then(|value| {
                let preset: &FxPreset = FX_PRESETS
                    .iter()
                    .find(|preset| preset.name.to_lowercase().contains(&value.to_lowercase()))
                    .ok_or_else(|| {
                        let names: Vec<&str> = FX_PRESETS.iter().map(|p| p.name).collect();
                        format!("préréglage inconnu « {value} » (disponibles : {})", names.join(", "))
                    })?;
                config.settings.fx = SynthFxOptions {
                    // Comme dans l'interface : la polyphonie reste la vôtre.
                    polyphony: config.settings.fx.polyphony,
                    ..preset.options
                }
                .clamped();
                changed = true;
                Ok(())
            }),
            "--test-tone" => {
                // Durée facultative : un nombre positif juste après l'option.
                // Bornée et finie : `inf`/`NaN`/`135e38` ne doivent pas
                // atteindre `Duration::from_secs_f32` (panique).
                let seconds = args
                    .get(index + 1)
                    .and_then(|next| next.parse::<f32>().ok())
                    .filter(|seconds| seconds.is_finite() && *seconds > 0.0 && *seconds <= 3600.0);
                if seconds.is_some() {
                    index += 1;
                }
                tone = Some(seconds.unwrap_or(3.0));
                Ok(())
            }
            "--doctor" => {
                doctor = true;
                Ok(())
            }
            other => Err(format!("option inconnue : {other} (voir --help)")),
        };

        if let Err(err) = result {
            eprintln!("erreur : {err}");
            return Some(2);
        }
        index += 1;
    }

    if changed {
        let config_file = storage::ConfigFile {
            settings: config.settings.clone(),
        };
        if let Err(err) = storage::save(&config_file) {
            eprintln!("erreur : {err}");
            return Some(1);
        }
        println!("Réglages enregistrés dans {}", storage::config_path().display());
    }

    // E17 : les effets clavier partent APRÈS la persistance réussie. Si la
    // sauvegarde a échoué, on est déjà sortis plus haut ; si l'envoi échoue,
    // l'erreur est explicite et la configuration enregistrée reste la vérité.
    if pending_restore {
        let port = config.settings.midi_input.clone();
        if !port.is_empty() {
            let sent = audio::send_local_control(&port, true).and_then(|message| {
                println!("{message}");
                for (param, value) in [(121u8, 0u8), (123u8, 0u8)] {
                    println!("{}", audio::send_control_change(&port, param, value)?);
                }
                Ok(())
            });
            if let Err(err) = sent {
                eprintln!("erreur : {err}");
                return Some(1);
            }
        }
    } else if let Some(enabled) = pending_local_control {
        let port = config.settings.midi_input.clone();
        if port.is_empty() {
            // Le réglage reste utile (aucun clavier à prévenir) : ce
            // n'est pas une erreur de commande.
            eprintln!("aucun clavier sélectionné : réglage enregistré, CC122 non envoyé");
        } else {
            match audio::send_local_control(&port, enabled) {
                Ok(message) => println!("{message}"),
                Err(err) => {
                    eprintln!("erreur : {err}");
                    return Some(1);
                }
            }
        }
    }

    if doctor {
        return Some(doctor_report(&config.settings));
    }

    if let Some(seconds) = tone {
        match play_test_tone(&config.settings, seconds) {
            Ok(()) => {}
            Err(err) => {
                eprintln!("erreur : {err}");
                return Some(1);
            }
        }
    }

    Some(0)
}

/// Lit la valeur qui suit une option.
fn value<'a>(args: &'a [String], index: &mut usize) -> Result<&'a str, String> {
    let option = args[*index].clone();
    *index += 1;
    args.get(*index)
        .map(String::as_str)
        .ok_or_else(|| format!("valeur manquante pour {option}"))
}

fn parse_number<T: std::str::FromStr>(value: &str, option: &str) -> Result<T, String> {
    value
        .parse::<T>()
        .map_err(|_| format!("{option} : « {value} » n'est pas un nombre"))
}

/// Retrouve une entrée MIDI par identifiant exact, sinon par morceau de nom.
fn match_input(inputs: &[(String, String)], query: &str) -> Option<(String, String)> {
    let query = query.trim().to_lowercase();
    inputs
        .iter()
        .find(|(id, _)| id.to_lowercase() == query)
        .or_else(|| {
            inputs
                .iter()
                .find(|(_, label)| label.to_lowercase().contains(&query))
        })
        .map(|(id, label)| (id.clone(), label.clone()))
}

fn render_status(settings: &Settings) -> String {
    let audio_config = AudioConfig {
        sample_rate: settings.sample_rate,
        buffer_frames: settings.buffer_frames,
    }
    .clamped();
    let mut out = String::new();
    out.push_str(&format!(
        "configuration      : {}\n",
        storage::config_path().display()
    ));
    let soundfont_state = if settings.soundfont.is_empty() {
        "aucun"
    } else if std::path::Path::new(&settings.soundfont).is_file() {
        "présent"
    } else {
        "introuvable"
    };
    out.push_str(&format!(
        "SoundFont          : {} ({soundfont_state})\n",
        if settings.soundfont.is_empty() {
            "—"
        } else {
            settings.soundfont.as_str()
        }
    ));
    let keyboard = if settings.midi_input.is_empty() {
        "aucun sélectionné".to_string()
    } else {
        let label = if settings.midi_input_label.is_empty() {
            "nom inconnu"
        } else {
            settings.midi_input_label.as_str()
        };
        let plugged = audio::list_midi_inputs()
            .iter()
            .any(|(id, _)| id == &settings.midi_input);
        format!(
            "{} [{}] — {}",
            label,
            settings.midi_input,
            if plugged { "branché" } else { "débranché" }
        )
    };
    out.push_str(&format!("Clavier MIDI       : {keyboard}\n"));
    let output = if settings.output_device.is_empty() {
        "périphérique par défaut".to_string()
    } else {
        settings.output_device.clone()
    };
    out.push_str(&format!("Sortie audio       : {output}\n"));
    out.push_str(&format!(
        "Échantillonnage    : {} Hz, tampon {} échantillons ({:.1} ms)\n",
        audio_config.sample_rate,
        audio_config.buffer_frames,
        audio_config.latency_ms()
    ));
    out.push_str(&format!(
        "Moteur             : interpolation {}, {} thread(s)\n",
        settings.interp_method, settings.cpu_cores
    ));
    out.push_str(&format!(
        "Gain               : {:.2} (0 à {:.0})\n",
        settings.gain,
        audio::MAX_GAIN
    ));
    #[allow(deprecated)]
    let program_name = crate::bridge::INSTRUMENTS
        .iter()
        .find(|(_, program)| settings.bank == 0 && *program == settings.program)
        .map(|(name, _)| *name);
    out.push_str(&format!(
        "Instrument (GM)    : banque {} programme {} ({})\n",
        settings.bank,
        settings.program,
        program_name.unwrap_or("instrument General MIDI")
    ));
    out.push_str(&format!(
        "Local control      : {}\n",
        if settings.local_control { "on" } else { "off" }
    ));
    out.push_str(&format!(
        "Effets             : réverbération {}, chorus {}{}\n",
        if settings.fx.reverb_on { "on" } else { "off" },
        if settings.fx.chorus_on { "on" } else { "off" },
        format_args!(", polyphonie {}", settings.fx.polyphony)
    ));
    if !settings.custom_presets.is_empty() {
        let names: Vec<&str> = settings
            .custom_presets
            .iter()
            .map(|preset| preset.name.as_str())
            .collect();
        out.push_str(&format!("Presets personnels : {}\n", names.join(", ")));
    }
    out
}

fn render_list(settings: &Settings) -> String {
    let mut out = String::new();
    out.push_str("Entrées MIDI :\n");
    let inputs = audio::list_midi_inputs();
    if inputs.is_empty() {
        out.push_str("  aucun clavier détecté (branchez-le, il sera repris automatiquement)\n");
    }
    for (id, label) in &inputs {
        let selected = if id == &settings.midi_input { " *" } else { "" };
        out.push_str(&format!("  {id:<12} {label}{selected}\n"));
    }
    out.push_str("Sorties audio :\n");
    let outputs = audio::list_output_devices();
    if outputs.is_empty() {
        out.push_str("  aucune sortie détectée\n");
    }
    for name in &outputs {
        let selected = if name == &settings.output_device { " *" } else { "" };
        out.push_str(&format!("  {name}{selected}\n"));
    }
    out.push_str("SoundFonts :\n");
    for (index, path) in settings.soundfonts.iter().enumerate() {
        let active = if index == settings.active_soundfont { " *" } else { " " };
        out.push_str(&format!(" {active}{path}\n"));
    }
    out.push_str("Préréglages d'effets : ");
    let names: Vec<&str> = FX_PRESETS.iter().map(|preset| preset.name).collect();
    out.push_str(&names.join(", "));
    out.push('\n');
    out.push_str("(* = sélection courante)\n");
    out
}

/// Passe la chaîne en revue, maillon par maillon, et rend un code d'erreur
/// si l'un d'eux ne répond pas : configuration, SoundFont, sortie audio,
/// clavier branché et joignable, puis envoi du CC122.
fn doctor_report(settings: &Settings) -> i32 {
    use std::sync::atomic::Ordering;

    let mut problems = 0u32;
    println!(
        "Diagnostic qfluidsynth-mobile {}",
        env!("CARGO_PKG_VERSION")
    );

    let config_path = storage::config_path();
    let config_state = if config_path.is_file() {
        "présente"
    } else {
        "absente, valeurs par défaut"
    };
    println!("  configuration : {} ({config_state})", config_path.display());

    let soundfont = settings
        .soundfonts
        .get(settings.active_soundfont)
        .cloned()
        .unwrap_or_default();
    if soundfont.is_empty() {
        problems += 1;
        println!("  SoundFont     : ✗ aucun SoundFont sélectionné (--soundfont CHEMIN)");
    } else if !std::path::Path::new(&soundfont).is_file() {
        problems += 1;
        println!("  SoundFont     : ✗ {soundfont} introuvable");
    } else {
        let size = std::fs::metadata(&soundfont)
            .map(|metadata| metadata.len() / 1024 / 1024)
            .unwrap_or(0);
        println!("  SoundFont     : ✓ {soundfont} ({size} Mo)");
    }

    crate::prepare_pipewire_latency(settings);
    match SynthAudio::new(
        &settings.soundfonts,
        settings.active_soundfont,
        &settings.output_device,
        settings.gain,
        &settings.fx,
        AudioConfig {
            sample_rate: settings.sample_rate,
            buffer_frames: settings.buffer_frames,
        },
        EngineOptions {
            interp_method: settings.interp_method,
            cpu_cores: settings.cpu_cores,
        },
        audio::CommandSender::default(),
    ) {
        Ok(audio) => {
            let described = audio.describe();
            std::thread::sleep(std::time::Duration::from_millis(700));
            let frames = audio.stats.frames.load(Ordering::Relaxed);
            let errors = audio.stats.underruns.load(Ordering::Relaxed);
            drop(audio);
            if frames == 0 {
                problems += 1;
                println!("  sortie audio  : ✗ {described} — aucune trame rendue");
            } else if errors > 0 {
                problems += 1;
                println!(
                    "  sortie audio  : ✗ {described} — {errors} erreur(s) de flux (essayez --list puis --output NOM)"
                );
            } else {
                println!("  sortie audio  : ✓ {described}, {frames} trames rendues");
            }
        }
        Err(err) => {
            problems += 1;
            println!("  sortie audio  : ✗ {err}");
        }
    }

    if settings.midi_input.is_empty() {
        problems += 1;
        println!("  clavier MIDI  : ✗ aucun sélectionné (--list, puis --midi-input NOM)");
    } else {
        let inputs = audio::list_midi_inputs();
        let label = match inputs.iter().find(|(id, _)| id == &settings.midi_input) {
            Some((_, label)) => label.clone(),
            None => {
                problems += 1;
                String::new()
            }
        };
        if label.is_empty() {
            println!(
                "  clavier MIDI  : ✗ {} ({}) débranché ou renommé",
                if settings.midi_input_label.is_empty() {
                    "clavier inconnu"
                } else {
                    settings.midi_input_label.as_str()
                },
                settings.midi_input
            );
        } else {
            match audio::resolve_local_control_target(&settings.midi_input) {
                Ok(_) => println!(
                    "  clavier MIDI  : ✓ {label} ({}), port joignable",
                    settings.midi_input
                ),
                Err(err) => {
                    problems += 1;
                    println!("  clavier MIDI  : ✗ {label} : {err}");
                }
            }
            // Aucun envoi ici : --doctor est un diagnostic en lecture seule.
            // Renvoyer le CC122 courant modifierait le clavier (allumer/
            // éteindre le local control dans son état sauvegardé), ce qui
            // contredit le rôle d'un diagnostic.
            println!(
                "  local control : {} configuré (On/Off enregistré : {} ; aucun message envoyé par le diagnostic)",
                if settings.local_control { "On" } else { "Off" },
                if settings.local_control { "On" } else { "Off" }
            );
        }
    }

    if problems == 0 {
        println!("\nRésultat : tout est prêt.");
        0
    } else {
        println!("\nRésultat : {problems} point(s) à corriger.");
        1
    }
}

/// Joue l'instrument courant quelques secondes pour vérifier la sortie réelle.
fn play_test_tone(settings: &Settings, seconds: f32) -> Result<(), String> {
    crate::prepare_pipewire_latency(settings);
    let audio = SynthAudio::new(
        &settings.soundfonts,
        settings.active_soundfont,
        &settings.output_device,
        settings.gain,
        &settings.fx,
        AudioConfig {
            sample_rate: settings.sample_rate,
            buffer_frames: settings.buffer_frames,
        },
        EngineOptions {
            interp_method: settings.interp_method,
            cpu_cores: settings.cpu_cores,
        },
        audio::CommandSender::default(),
    )?;
    println!("Sortie obtenue : {}", audio.describe());
    audio.midi_program_change(0, settings.bank, settings.program);
    audio.start_preview(settings.bank, settings.program, seconds);
    println!(
        "Essai sonore : banque {} instrument {} pendant {seconds} s…", 
        settings.bank, settings.program
    );
    // Dernière garde (le parse CLI borne déjà) : une durée non finie ou
    // négative ne doit jamais paniquer dans `from_secs_f32`.
    let seconds = if seconds.is_finite() && seconds > 0.0 {
        seconds.min(3600.0)
    } else {
        3.0
    };
    std::thread::sleep(std::time::Duration::from_secs_f32(seconds + 0.5));
    audio.stop_preview();
    // Un flux muet mais en erreur doit se voir dans le code de sortie : la
    // commande sert justement à vérifier la chaîne audio.
    let errors = audio
        .stats
        .underruns
        .load(std::sync::atomic::Ordering::Relaxed);
    if errors > 0 {
        return Err(format!(
            "{errors} erreur(s) du flux audio pendant l'essai — essayez --list puis --output NOM"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs() -> Vec<(String, String)> {
        vec![
            ("raw:0,0,0".to_string(), "Yamaha Digital Piano (hw:0,0,0)".to_string()),
            ("28:0".to_string(), "Yamaha Digital Piano - MIDI 1".to_string()),
            ("14:0".to_string(), "Midi Through - Midi Through Port-0".to_string()),
        ]
    }

    #[test]
    fn matches_a_device_by_id_or_by_name() {
        assert_eq!(match_input(&inputs(), "28:0").unwrap().0, "28:0");
        assert_eq!(match_input(&inputs(), "yamaha").unwrap().0, "raw:0,0,0");
        assert_eq!(match_input(&inputs(), "MIDI 1").unwrap().0, "28:0");
        assert_eq!(match_input(&inputs(), "Roland"), None);
    }

    #[test]
    fn status_mentions_both_audio_settings_and_controls() {
        let text = render_status(&Settings::default());
        assert!(text.contains("Échantillonnage"));
        assert!(text.contains("48000 Hz"));
        assert!(text.contains("tampon 128"));
        assert!(text.contains("Local control"));
    }
}
