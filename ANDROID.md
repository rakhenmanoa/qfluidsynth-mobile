# Portage Android

Le portage Android réutilise l'interface QML, le pont CXX-Qt et le moteur
FluidSynth/CPAL, et remplace toute la couche Linux spécifique :

| Linux | Android |
| --- | --- |
| ALSA séquenceur + RawMIDI (`alsa`) | API `android.media.midi` via JNI (`src/android.rs`, `android/src/com/qfluidsynthmobile/AndroidMidi.java`) |
| CPAL/ALSA + PipeWire (`PIPEWIRE_LATENCY`) | CPAL/Oboe (Android, API 28+), aucun réglage PipeWire |
| `/sys` USB et cartes ALSA | `MidiDeviceInfo` + `UsbDevice` (nom, fabricant, produit, vid:pid, n° de série, ports) |
| `~/.config/qfluidsynth-mobile` | dossier privé `Context.getFilesDir()` |
| SoundFont par chemin | sélecteur Qt (`content://` copié dans `files/soundfonts/`) |
| CLI `--status`, `--doctor`… | réservée au bureau (`cli` absent de l'APK) |

## Architecture

- `src/lib.rs` : bibliothèque partagée ; le binaire Linux (`src/main.rs`) et
  l'entrée Android `qfluidsynth_android_main` (appelée par
  `android_main.cpp`) utilisent le même démarrage QML.
- `src/audio.rs` : les fonctions ALSA/sysfs sont sous
  `#[cfg(not(feature = "android-port"))]` ; avec la feature `android-port`,
  `audio` réexporte les équivalents de `src/android.rs` avec les mêmes
  signatures, le pont QML reste inchangé.
- `src/android.rs` : JNI (énumération, sessions, réception MIDI avec running
  status, CC122, fiche clavier + SysEx Yamaha, import SoundFont), et
  `JNI_OnLoad` qui initialise `ndk-context` pour Oboe/CPAL.
- `android/src/com/qfluidsynthmobile/AndroidMidi.java` : pont Java, contexte
  obtenu via Qt (`QtNative.activity()` avec repli `ActivityThread`).
- `android/CMakeLists.txt`, `android/AndroidManifest.xml`, `android/build.sh` :
  build Qt 6 Android + Rust NDK et APK.

## Prérequis de build

- Qt 6 pour Android (`android_arm64_v8a`) + Qt 6 hôte (pour `cxx-qt`), avec
  `QT_ANDROID` et `QT_HOST_PATH`.
- SDK/NDK Android (minSdk 28), JDK 17.
- Cible Rust : `rustup target add aarch64-linux-android`.
- `libfluidsynth` (et ses dépendances, GLib) compilée pour le NDK arm64-v8a,
  exposée par `FLUIDSYNTH_ANDROID_PREFIX`.

Le script attend aussi que `qmake` de Qt Android soit visible pour
`cxx-qt-build` (il exporte `QMAKE`).

```bash
export QT_ANDROID=~/Qt/6.x.y/android_arm64_v8a
export QT_HOST_PATH=~/Qt/6.x.y/gcc_64
export ANDROID_NDK_ROOT=~/Android/Sdk/ndk/<version>
export FLUIDSYNTH_ANDROID_PREFIX=~/android-prefix
rustup target add aarch64-linux-android
./android/build.sh
```

L'APK est produit dans `build-android/android-build/build/outputs/apk/release/`.

## Fonctionnement sur l'appareil

- Au démarrage, aucun clavier n'est connecté automatiquement (comportement
  identique au bureau) ; la liste vient de `MidiManager` et un fil interroge
  les périphériques toutes les 400 ms pour la reconnexion automatique.
- La réception MIDI lit les octets bruts (running status, SysEx ignoré côté
  notes) et produit les mêmes commandes que le moteur (notes, programme,
  sustain CC64, CC120/123).
- La fiche Info affiche les champs `MidiDeviceInfo`/`UsbDevice` ; le nombre de
  touches n'est pas exposé par Android et reste « Non exposé… » sans réponse
  SysEx vérifiée. La vitesse USB et les interfaces détaillées ne sont pas
  accessibles sans permission USB supplémentaire.
- Le sélecteur de fichiers Qt renvoie une URI `content://` : elle est copiée
  dans le stockage privé avant chargement par FluidSynth.

## Vérification automatique (CI)

Le workflow `.github/workflows/release.yml` vérifie chaque APK arm64-v8a
avant publication :

- signature (`apksigner verify`, schémas v1/v2/v3), alignement `zipalign` ;
- manifeste et contenu (`aapt dump badging`, bibliothèques Qt/libqfluidsynth
  et classe Java `AndroidMidi` présentes, non debuggable) ;
- un job `emulator` construit une variante x86_64 pour installer et démarrer
  l'application sur un émulateur Android 35 (processus actif, activité au
  premier plan, absence de crash dans logcat). Le test est ignoré avec un
  avertissement si `/dev/kvm` n'est pas disponible ; le logcat est conservé
  en artefact.

## Limites connues de ce portage

- L'APK arm64-v8a n'est pas exécuté sur un appareil Android réel par la CI ;
  le démarrage est vérifié sur émulateur avec la variante x86_64.
- Le build Qt/CMake Android + `cxx-qt` + FluidSynth NDK peut demander des
  ajustements de chemins (`QMAKE`, sysroot GLib) selon le kit installé.
- Pas de service de premier plan ni de focus audio : la lecture s'arrête
  lorsque Android met l'application en arrière-plan.
- La permission USB est gérée par le service MIDI Android ; certains
  appareils peuvent demander une confirmation au branchement.
