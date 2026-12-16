# qfluidsynth-mobile

## Ligne de commande

Sans argument, l'interface graphique démarre. Avec un argument, la même
configuration est lue et modifiée depuis le terminal, sans interface :

```sh
qfluidsynth-mobile -h                  # toutes les options, en français
qfluidsynth-mobile -v                  # version et chemin de la configuration
qfluidsynth-mobile -s                  # état : clavier, sortie, latence, effets
qfluidsynth-mobile -l                  # claviers, sorties et SoundFonts détectés
qfluidsynth-mobile --midi-input Yamaha --local-control off
qfluidsynth-mobile --buffer 256 --sample-rate 44100 --gain 0.8
qfluidsynth-mobile --program 40 --test-tone 2
qfluidsynth-mobile --restore-keyboard   # clavier redevenu muet après Local control
qfluidsynth-mobile --doctor             # quelle étape ne répond pas ?
```

`--test-tone` joue l'instrument courant puis quitte, et renvoie un code non nul
si le flux audio a signalé des erreurs.

`--doctor` passe la chaîne en revue — configuration, SoundFont, sortie audio,
clavier branché et joignable, envoi du CC122 — puis sort en code 1 en listant
les points à corriger. Il renvoie l'état courant du Local control, donc il ne
change rien au clavier.

`--restore-keyboard` renvoie Local On au clavier puis réinitialise ses
contrôleurs (CC121, CC123) : un clavier resté en sourdine après un changement de
Local control rejoue sans qu'on redémarre quoi que ce soit. Dans l'interface, le
bouton « Rétablir le clavier » fait la même chose et réabonne en plus l'entrée
MIDI.
 — Contrôleur de clavier MIDI sous Linux

Application **Rust** + **Qt 6 QML** (`cxx-qt`) + **CPAL** qui fait de
l'ordinateur le synthétiseur d'un clavier MIDI USB sous Linux : les notes du
clavier sont reçues via ALSA sequencer et synthétisées en temps réel par
**FluidSynth** à partir d'un SoundFont (`.sf2` / `.sf3`), puis jouées sur la
sortie audio choisie.

## Fonctionnalités

- **Entrée MIDI** : sélection du périphérique d'entrée ALSA (clavier USB…),
  notes on/off avec vélocité, changements de programme et all-notes-off
  transmis à FluidSynth.
- **Clavier visuel** : en haut de la page *Clavier MIDI*, les 88 touches
  (A0–C8) s'allument en temps réel avec le nom des notes tenues sous le
  clavier. Il est aussi jouable à la souris (clic et glissando), sans
  clavier MIDI branché. All-notes-off et débranchement éteignent les
  touches.
- **Local control on/off** (activé par défaut, désactivable dans l'application) : envoi du CC 122 (`B0 7A 00` = Off, `B0 7A 7F` = On) au clavier via un abonnement ALSA sequencer au port writable du clavier, avec repli RawMIDI `hw:N,0,0` puis `amidi -p hw:N,0,0 -S "B0 7A xx"`. Désactivé, le son direct du clavier est coupé et seul l'ordinateur sonne ; activé, le clavier garde son son interne. Le statut confirme la cible réellement touchée (ex. `Local Off envoyé à Yamaha (hw:1,0,0) …`). Le message s'efface après quelques secondes, sauf s'il signale une panne.
- **Onglet FluidSynth (façon qsynth)** : réglages temps réel du synthétiseur — réverbération (`synth.reverb.*` : activation, taille de la pièce, amortissement, niveau, largeur stéréo) et chorus (`synth.chorus.*` : activation, nombre de voix, niveau, vitesse, profondeur, type sinusoïde/triangle),   plus la polyphonie. Les effets sont coupés par défaut (comme `-R 0 -C 0`) ; chaque modification est appliquée immédiatement au moteur en cours de lecture et sauvegardée dans la configuration.
- **Préréglages d'effets** : trois jeux complets applicables d'un clic — **Sec** (aucun effet), **Hall** (grande réverbération) et **Chorus large** (chorus à 5 voix) — qui laissent la polyphonie intacte. Vos propres jeux d'effets peuvent être **enregistrés sous un nom** (mis à jour si le nom existe déjà) puis appliqués ou supprimés.
- **Branchement à chaud** : la liste des entrées MIDI se met à jour dès qu'un clavier est branché ou débranché (annonces `System:Announce` du séquenceur ALSA), sans bouton *Rafraîchir*. Après un rebranchement, le clavier est repris automatiquement : son identifiant ALSA change, son nom non.
- **Réglages moteur** : interpolation FluidSynth (`fluid_synth_set_interp_method` : aucune, linéaire, 4e ou 7e ordre) et threads de rendu (`synth.cpu-cores`).
- **Diagnostic** : nombre de voix actives et son pic, et **compteur de défauts de tampon** (erreurs du callback audio). Autant de signaux qui disent si un tampon de 64 échantillons tient vraiment sur la machine.
  Repérage du port Yamaha : `amidi -l` puis `amidi -p hw:1,0,0 -S "B0 7A 00"` (Local Off) / `"B0 7A 7F"` (Local On), en remplaçant `hw:1,0,0` par le port indiqué par `amidi -l`.
- **SoundFonts** : chargement de plusieurs fichiers `.sf2` / `.sf3` (sélecteur
  de fichiers ou chemin), validation immédiate, choix du SoundFont actif et
  retrait de la liste.
- **Sortie audio** : choix du périphérique de sortie CPAL (par défaut : sortie
  système PipeWire / PulseAudio / ALSA).
- **Gain** réglable sur l'échelle FluidSynth (0–10, défaut **5** comme `fluidsynth -g 5`) appliqué directement au synthétiseur.
- **Echantillonnage et tampon** réglables (44,1 / 48 / 88,2 / 96 kHz ; 64 à 1024 échantillons), avec la latence résultante affichée. Le tampon est imposé au pilote pour éviter la latence par défaut.
- **Instrument** General MIDI par défaut (programme du canal 0), avec aperçu
  sonore de 4 secondes pour tester l'instrument et le SoundFont.
- Réglages persistés en JSON dans
  `$XDG_CONFIG_HOME/qfluidsynth-mobile/config.json` (ou
  `~/.config/qfluidsynth-mobile/config.json`).
- Le rendu audio vit dans le callback CPAL, piloté par une file lock-free,
  sans verrou ni allocation par note.

## Prérequis

- Rust (`rustc` >= 1.85, `cargo`)
- Qt 6 (`qt6-base`, `qt6-declarative`, `clang`)
- `libfluidsynth` (`fluidsynth` sous Arch) et `pkg-config`
- Un SoundFont : `fluidsynth` fournit `/usr/share/soundfonts/FluidR3_GM.sf2`
- Un serveur audio (PipeWire, PulseAudio ou ALSA)
- Un clavier MIDI USB (ou tout autre périphérique MIDI ALSA) pour jouer

## Compilation & lancement

```bash
cargo build --release
cargo run --release
```

L'application s'ouvre dans une fenêtre portrait de 420 × 880, adaptée aux
écrans de téléphone (Phosh, Plasma Mobile, Wayland mobile) comme au bureau.

### Réglages audio par défaut (alignés sur la commande de référence)

```bash
PIPEWIRE_LATENCY=128/48000 pw-jack fluidsynth -g 5 -a jack -j -m alsa_seq -o midi.autoconnect=1 -r 48000 -R 0 -C 0 /usr/share/soundfonts/FluidR3_GM.sf2
```

L'application reprend ces valeurs : **gain 5** (curseur 0–10), **48 000 Hz** par défaut (`-r 48000`), **reverb/chorus coupés**, autoconnexion au clavier sélectionné (équivalent `midi.autoconnect=1`).

**Latence** : le tampon audio est **imposé au pilote** (`BufferSize::Fixed`) au lieu de laisser ALSA/PipeWire choisir des tailles de plusieurs dizaines de millisecondes. Défaut **128 échantillons à 48 kHz ≈ 2,7 ms** de sortie, réglable dans l'application (64 à 1024 échantillons) avec la latence affichée en direct ; `PIPEWIRE_LATENCY` est posée à la même valeur avant l'ouverture du flux et réajustée à chaque changement, sans jamais écraser une valeur que l'utilisateur a définie lui-même. Si un pilote refuse le tampon fixe, l'application retombe sur son tampon par défaut et le signale. Un tampon trop petit provoque des craquements : 64 échantillons n'est pas garanti sur toutes les machines.

Lancement basse latence recommandé :

```bash
PIPEWIRE_LATENCY=128/48000 pw-jack ./target/release/qfluidsynth-mobile
```


### Paquet Arch Linux (.pkg.tar.xz)

```bash
cd packaging
rm -rf src pkg qfluidsynth-mobile
PKGEXT='.pkg.tar.xz' makepkg -si
```

ou, pour seulement produire le fichier :

```bash
cd packaging
PKGEXT='.pkg.tar.xz' makepkg -sf
sudo pacman -U qfluidsynth-mobile-0.1.7-1-x86_64.pkg.tar.zst
```

Le `PKGBUILD` désactive `CFLAGS`/`CXXFLAGS`/`LDFLAGS` de `makepkg.conf`
(`unset`) : leurs flags LTO/GCC entrent en conflit avec le lien cxx-qt
(symboles Qt indéfinis). Sans cela, la compilation directe `cargo build`
fonctionne, mais pas celle lancée par `makepkg`.

## Utilisation

1. **Clavier MIDI (USB)** : branchez le clavier, cliquez sur
   **Rafraîchir les périphériques**, puis choisissez l'entrée dans la liste.
   La connexion est relancée automatiquement au démarrage si elle était
   enregistrée. **Local control** est activé par
   défaut : le clavier garde son son direct en plus de l'ordinateur.
   Coupez-le dans le panneau pour n'entendre que FluidSynth (pas de double son).
5. **Onglet « FluidSynth »** : partez d'un préréglage (**Sec**, **Hall**,
   **Chorus large**) puis affinez la réverbération et le chorus en temps
   réel, ainsi que la polyphonie ; les valeurs sont sauvegardées et
   réappliquées au prochain démarrage. **Tester l'instrument** y vérifie
   le rendu avec les effets.
2. **Sortie audio** : choisissez le périphérique de sortie et réglez le
   **Gain**.
3. **SoundFonts** : **Ajouter un SoundFont…**, choisissez le SoundFont actif
   dans la liste (un SoundFont retiré ne peut pas être le dernier restant).
4. **Instrument** : programme General MIDI par défaut ; **Tester
   l'instrument** joue un court motif pour vérifier le rendu.

## Tests

```bash
cargo test
```

Les tests couvrent la sérialisation des réglages et la migration depuis
l'ancienne configuration (voir ci-dessous).

## Migration

qfluidsynth-mobile succède à l'application de réveil `synth-alarm` du même
code. La fonctionnalité d'alarme a été retirée ; l'application ne sert plus
qu'au contrôle de clavier MIDI.

La configuration est maintenant lue dans
`~/.config/qfluidsynth-mobile/config.json`. Si ce fichier n'existe pas encore
mais qu'un ancien `~/.config/synth-alarm/config.json` existe, il est lu en
migration : les réglages MIDI (SoundFont, entrée, sortie, gain, local
control, programme) sont conservés, les anciens champs d'alarme sont
ignorés. La prochaine sauvegarde écrit le nouveau fichier.

## Limites connues

- Le routage MIDI temps réel dépend des entrées ALSA sequencer visibles sur
  la machine ; un clavier branché après le choix peut nécessiter un
  **Rafraîchir les périphériques**.
- Tous les claviers ne respectent pas le Local Control (CC 122) : sur
  certains modèles, la coupure du son direct se fait uniquement depuis le
  panneau du clavier.
- FluidSynth charge les SoundFonts au démarrage du moteur audio ; changer de
  SoundFont reconstruit le moteur (léger décrochage audio).
- Les lignes `ALSA lib …` (greffons OSS/a52 absents, cartes inexistantes)
  sont filtrées à l'affichage : elles ne signalent aucune panne. Lancez
  `QFLUIDSYNTH_ALSA_LOGS=1 qfluidsynth-mobile` pour les revoir.
- L'avertissement `SDL3 not initialized` de FluidSynth est écarté à la
  source : il concerne le pilote audio de FluidSynth, que l'application
  n'utilise pas (la sortie passe par CPAL). Les autres avertissements et
  erreurs de FluidSynth restent affichés.
- L'AppImage bureau embarque les plugins de plateforme xcb et Wayland (avec ses plugins shell/décoration/intégration graphique) : elle fonctionne nativement sous Wayland comme sous X11/XWayland.

## Android

L'APK (arm64-v8a) est produit par la CI GitHub à partir d'un tag `v*` et publié dans la release avec l'AppImage.

- **Clavier MIDI USB** : détection et sessions via `android.media.midi.MidiManager` (classe USB Audio/MIDI class-compliant).
- **Audio** : sortie Oboe/AAudio via CPAL ; le SoundFont General MIDI `FluidR3_GS.sf2` (licence MIT, voir `android/assets/soundfonts/`) est embarqué dans l'APK et copié au premier lancement dans le stockage privé.
- **SoundFonts** : le sélecteur Android (Storage Access Framework, URI `content://` conservée telle quelle) permet d'importer n'importe quel `.sf2` / `.sf3` ; le fichier choisi est copié dans `files/soundfonts/`. Aucune permission de stockage n'est requise ni demandée (seule la permission des notifications l'est sur Android 13+).
- **Notification** : un service au premier plan affiche une notification permanente « Synthétiseur MIDI prêt » (permission notifications demandée sur Android 13+) et maintient le processus actif.
- **Stockage** : configuration et SoundFonts vivent dans le dossier privé de l'application (`Context.getFilesDir()`).
- **Icône** : icône de lanceur adaptative (fond sombre, motif du synthétiseur) déclinée en `mipmap` mdpi à xxxhdpi.
- **Limite** : le fonctionnement Android est vérifié sur émulateur (démarrage, contexte, SoundFont, flux Oboe, notification) ; le clavier MIDI USB et l'import de fichier réel restent à valider sur un appareil physique.
