use qfluidsynth_mobile::{cli, run_gui};

fn main() {
    // Une commande en ligne de commande (--help, --status, --buffer 256…)
    // s'exécute sans interface ; sans argument, le QML démarre.
    if let Some(code) = cli::run() {
        std::process::exit(code);
    }
    std::process::exit(run_gui());
}
