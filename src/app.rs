//! Création de l'instance Qt.
//!
//! `QQmlApplicationEngine` a besoin d'une `QGuiApplication` déjà construite,
//! ce que `cxx-qt-lib` ne sait pas faire : l'instance est créée en C++.

use std::ffi::CString;
use std::os::raw::{c_char, c_int};

extern "C" {
    fn qfluidsynth_mobile_app_create(application_name: *const c_char);
    fn qfluidsynth_mobile_app_exec() -> c_int;
}

/// Crée l'instance `QGuiApplication` (à appeler avant tout objet Qt).
pub fn create(application_name: &str) {
    let name = CString::new(application_name).unwrap_or_default();
    unsafe { qfluidsynth_mobile_app_create(name.as_ptr()) }
}

/// Lance la boucle d'évènements Qt et renvoie le code de sortie.
pub fn exec() -> i32 {
    unsafe { qfluidsynth_mobile_app_exec() }
}
