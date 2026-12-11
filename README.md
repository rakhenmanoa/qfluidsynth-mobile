# synth-alarm — Réveil FluidSynth

Application d'alarme à interface mobile portrait, en **Rust** + **Qt 6 QML**
(`cxx-qt`) + **CPAL**, dont les sonneries sont des motifs MIDI synthétisés par
**FluidSynth** à partir d'un SoundFont (`.sf2` / `.sf3`).

## Fonctionnalités

- Alarmes multiples : heure, nom, activation, et répétition par jour de la
  semaine (ou alarme unique, désactivée automatiquement après avoir sonné).
- Sonnerie générée par FluidSynth : motif de 16 notes joué en boucle, avec un
  instrument General MIDI choisi parmi une liste (vibraphone, xylophone,
  cloches, piano, leads, etc.).
- SoundFont configurable dans l'application (sélecteur de fichier, validation
  immédiate du fichier) avec le `FluidR3_GM.sf2` du système par défaut.
- Volume de sonnerie, délai de snooze réglables, essai de la sonnerie sur
  4 secondes.
- Écran de sonnerie plein écran avec animation, **Snooze** et **Arrêter**.
- Alarmes et réglages persistés en JSON dans
  `$XDG_CONFIG_HOME/synth-alarm/config.json` (ou
  `~/.config/synth-alarm/config.json`).
- Le rendu audio est fait dans un flux **CPAL** : le synthétiseur vit dans le
  callback, piloté par une file lock-free, sans verrou ni allocation par note.

## Prérequis

- Rust (`rustc` >= 1.85, `cargo`)
- Qt 6 (`qt6-base`, `qt6-declarative`, `clang`)
- `libfluidsynth` (`fluidsynth` sous Arch) et `pkg-config`
- Un SoundFont : `fluidsynth` fournit `/usr/share/soundfonts/FluidR3_GM.sf2`
- Un serveur audio (PipeWire, PulseAudio ou ALSA)

## Compilation & lancement

```bash
cargo build --release
cargo run --release
```

L'application s'ouvre dans une fenêtre portrait de 420 × 880, adaptée aux
écrans de téléphone (Phosh, Plasma Mobile, Wayland mobile) comme au bureau.

## Utilisation

1. Onglet **Alarmes** → bouton **+** : choisissez l'heure avec les molettes,
   les jours (aucun jour = alarme unique), un nom et un instrument.
2. Onglet **Réglages** : sélectionnez le SoundFont, l'instrument par défaut, le
   volume et le délai de snooze. **Tester la sonnerie** joue le motif 4 s.
3. Quand une alarme se déclenche, **Snooze** reprogramme la sonnerie et
   **Arrêter** la coupe.

## Tests

```bash
cargo test
```

Les tests couvrent la sérialisation, les règles de répétition/snooze, l'heure
locale et un rendu réel de note avec le SoundFont du système (vérifie que
FluidSynth produit du signal, sans ouvrir de sortie audio).

## Limites connues

- L'application doit être ouverte pour qu'une alarme sonne : aucune
  intégration avec le réveil système, les notifications ou la veille profonde
  d'Android/iOS. C'est une application Qt pour Linux (bureau et mobile Linux).
- FluidSynth ouvre le SoundFont au démarrage du moteur audio ; un fichier
  remplacé à chaud nécessite de le re-sélectionner.
