// Fichier QML factice : jamais chargé à l'exécution. Il existe uniquement pour
// que le scan d'imports d'androiddeployqt (qmlimportscanner) voie les modules
// utilisés par le vrai qml/Main.qml (compilé côté Rust dans le .so) et
// embarque leurs plugins dans l'APK : Layouts, Dialogs, Controls.Basic.
import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Dialogs

Item {}
