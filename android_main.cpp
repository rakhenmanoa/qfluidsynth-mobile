// Entrée native Android : QtActivity charge libqfluidsynth_mobile.so et
// appelle main(). Le démarrage QML/audio/MIDI vit dans la bibliothèque Rust
// (qfluidsynth_android_main), partagé avec le binaire Linux.
#include <cstdint>

extern "C" int qfluidsynth_android_main();

int main(int argc, char **argv) {
    (void)argc;
    (void)argv;
    return qfluidsynth_android_main();
}
