mod app;
mod audio;
mod bridge;
mod scheduler;
mod storage;
mod timeutil;

use cxx_qt_lib::{QQmlApplicationEngine, QUrl};

fn main() {
    app::create("qfluidsynth-mobile");

    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from(
            "qrc:/qt/qml/com/synthalarm/qml/Main.qml",
        ));
    }

    std::process::exit(app::exec());
}
