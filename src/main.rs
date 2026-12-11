mod app;
mod audio;
mod bridge;
mod storage;

use cxx_qt_lib::{QQmlApplicationEngine, QUrl};

fn main() {
    app::create("qfluidsynth-mobile");

    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from(
            "qrc:/qt/qml/com/qfluidsynthmobile/qml/Main.qml",
        ));
    }

    std::process::exit(app::exec());
}
