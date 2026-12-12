import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Dialogs
import com.qfluidsynthmobile 1.0

ApplicationWindow {
    id: root

    width: 420
    height: 880
    minimumWidth: 360
    minimumHeight: 600
    visible: true
    title: "qfluidsynth-mobile — Contrôleur MIDI"

    readonly property color bg: "#0b0e14"
    readonly property color surface: "#141a24"
    readonly property color surfaceAlt: "#1b2330"
    readonly property color field: "#10151e"
    readonly property color border: "#26303f"
    readonly property color text: "#eef3fb"
    readonly property color muted: "#8d9aad"
    readonly property color accent: "#5eead4"
    readonly property color accentText: "#04211c"
    readonly property color danger: "#fb7185"
    readonly property color dangerText: "#2a0710"
    readonly property color warning: "#fbbf24"

    color: bg

    palette.window: bg
    palette.windowText: text
    palette.text: text
    palette.button: surfaceAlt
    palette.buttonText: text
    palette.base: field
    palette.alternateBase: surfaceAlt
    palette.highlight: accent
    palette.highlightedText: accentText
    palette.mid: border
    palette.dark: bg

    property var instruments: []
    readonly property var instrumentNames: instruments.map(function (item) {
        return item.name
    })
    readonly property var outputDevices: {
        try { var p = JSON.parse(controller.output_devices_json || "[]"); return p instanceof Array ? p : [] } catch (e) { return [] }
    }
    readonly property var midiInputs: {
        try { var p = JSON.parse(controller.midi_inputs_json || "[]"); return p instanceof Array ? p : [] } catch (e) { return [] }
    }
    readonly property var soundfonts: {
        try { var p = JSON.parse(controller.soundfonts_json || "[]"); return p instanceof Array ? p : [] } catch (e) { return [] }
    }

    function indexOfProgram(program) {
        for (var i = 0; i < instruments.length; ++i) {
            if (instruments[i].program === program)
                return i
        }
        return 0
    }

    function midiIndex() {
        for (var i = 0; i < midiInputs.length; ++i) {
            if (midiInputs[i].id === controller.midi_input)
                return i
        }
        return -1
    }

    function baseName(path) {
        var parts = ("" + path).split("/")
        return parts[parts.length - 1] || ("" + path)
    }

    MidiController {
        id: controller
    }

    Component.onCompleted: {
        try {
            instruments = JSON.parse(controller.instruments_json)
        } catch (error) {
            instruments = []
        }
        controller.start()
    }

    component ActionButton: Rectangle {
        id: control

        property alias text: label.text
        property bool primary: false
        property bool danger: false
        property bool compact: false
        signal clicked()

        implicitWidth: Math.max(compact ? 56 : 84, label.implicitWidth + (compact ? 22 : 36))
        implicitHeight: compact ? 38 : 50
        radius: height / 2
        color: control.danger ? root.danger
                              : control.primary ? root.accent
                                                : root.surfaceAlt
        border.width: control.primary || control.danger ? 0 : 1
        border.color: root.border
        opacity: control.enabled ? 1 : 0.35

        Behavior on opacity {
            NumberAnimation { duration: 120 }
        }

        Text {
            id: label
            anchors.centerIn: parent
            color: control.danger ? root.dangerText
                                  : control.primary ? root.accentText
                                                    : root.text
            font.pixelSize: control.compact ? 13 : 15
            font.bold: true
        }

        MouseArea {
            anchors.fill: parent
            enabled: control.enabled
            cursorShape: Qt.PointingHandCursor
            onClicked: control.clicked()
        }
    }

    component Card: Rectangle {
        radius: 20
        color: root.surface
        border.width: 1
        border.color: root.border
        Layout.fillWidth: true
    }

    component SectionTitle: Text {
        color: root.text
        font.pixelSize: 16
        font.bold: true
    }

    component FieldLabel: Text {
        color: root.muted
        font.pixelSize: 12
    }

    component StyledCombo: ComboBox {
        id: combo
        font.pixelSize: 14
        background: Rectangle {
            implicitHeight: 46
            radius: 12
            color: root.field
            border.width: 1
            border.color: combo.activeFocus ? root.accent : root.border
        }
        contentItem: Text {
            leftPadding: 14
            rightPadding: 30
            text: combo.displayText
            color: root.text
            font: combo.font
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
        indicator: Text {
            x: combo.width - width - 12
            y: (combo.height - height) / 2
            text: "▾"
            color: root.muted
            font.pixelSize: 14
        }
    }

    component StyledSlider: Slider {
        id: slider
        background: Rectangle {
            x: slider.leftPadding
            y: slider.topPadding + slider.availableHeight / 2 - height / 2
            width: slider.availableWidth
            height: 6
            radius: 3
            color: root.border
            Rectangle {
                width: slider.visualPosition * parent.width
                height: parent.height
                radius: 3
                color: root.accent
            }
        }
        handle: Rectangle {
            x: slider.leftPadding + slider.visualPosition * (slider.availableWidth - width)
            y: slider.topPadding + slider.availableHeight / 2 - height / 2
            width: 22
            height: 22
            radius: 11
            color: root.text
            border.width: 4
            border.color: root.accent
        }
    }

    Flickable {
        anchors.fill: parent
        contentWidth: width
        contentHeight: mainColumn.implicitHeight + 40
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        ColumnLayout {
            id: mainColumn
            x: 16
            y: 4
            width: parent.width - 32
            spacing: 12

            // ── En-tête ────────────────────────────────────────────────
            ColumnLayout {
                Layout.fillWidth: true
                Layout.topMargin: 14
                spacing: 3

                Text {
                    text: "qfluidsynth-mobile"
                    color: root.text
                    font.pixelSize: 28
                    font.bold: true
                }

                Text {
                    text: "Contrôleur de clavier MIDI · FluidSynth"
                    color: root.muted
                    font.pixelSize: 13
                }

                Text {
                    Layout.fillWidth: true
                    text: controller.midi_input !== ""
                        ? "Entrée MIDI connectée — les notes du clavier sont synthétisées par l'ordinateur."
                        : "Aucun clavier sélectionné : choisissez votre clavier MIDI USB ci-dessous."
                    color: controller.midi_input !== "" ? root.accent : root.warning
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }
            }

            // ── Clavier MIDI ───────────────────────────────────────────
            Card {
                implicitHeight: midiColumn.implicitHeight + 32

                ColumnLayout {
                    id: midiColumn
                    anchors.fill: parent
                    anchors.margins: 16
                    spacing: 10

                    SectionTitle { text: "Clavier MIDI (USB)" }

                    Text {
                        Layout.fillWidth: true
                        text: "Périphérique d'entrée ALSA sequencer lu en temps réel : notes, vélocité et changements de programme vers FluidSynth."
                        color: root.muted
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }

                    FieldLabel { text: "Entrée MIDI" }

                    StyledCombo {
                        Layout.fillWidth: true
                        textRole: "label"
                        valueRole: "id"
                        model: root.midiInputs
                        currentIndex: root.midiIndex()
                        onActivated: controller.apply_midi_input(currentValue)
                    }

                    Text {
                        visible: root.midiInputs.length === 0
                        Layout.fillWidth: true
                        text: "Aucune entrée MIDI détectée. Branchez le clavier USB, puis « Rafraîchir »."
                        color: root.warning
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }

                    ActionButton {
                        text: "Rafraîchir les périphériques"
                        compact: true
                        onClicked: controller.refresh_devices()
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        height: 1
                        color: root.border
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 12

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2

                            Text {
                                text: "Local control"
                                color: root.text
                                font.pixelSize: 15
                                font.bold: true
                            }

                            Text {
                                Layout.fillWidth: true
                                text: " Désactivé : le son interne du clavier est coupé, seul FluidSynth sonne. Activé : le clavier garde son son direct. Envoi CC 122 (B0 7A 00 / 7F) via abonnement ALSA, repli RawMIDI hw:N,0,0 / amidi — le statut confirme la cible réellement touchée."
                                color: root.muted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                        }

                        Switch {
                            checked: controller.local_control
                            onToggled: controller.apply_local_control(checked)
                        }
                    }
                }
            }

            // ── Sortie audio ───────────────────────────────────────────
            Card {
                implicitHeight: outputColumn.implicitHeight + 32

                ColumnLayout {
                    id: outputColumn
                    anchors.fill: parent
                    anchors.margins: 16
                    spacing: 10

                    SectionTitle { text: "Sortie audio" }

                    FieldLabel { text: "Périphérique de sortie" }

                    StyledCombo {
                        Layout.fillWidth: true
                        model: root.outputDevices
                        currentIndex: Math.max(0, root.outputDevices.indexOf(controller.output_device))
                        onActivated: controller.apply_output_device(currentText)
                    }

                    Text {
                        Layout.fillWidth: true
                        text: "Vide = sortie par défaut du système (PipeWire / PulseAudio / ALSA). Défauts alignés sur pw-jack fluidsynth : 48 kHz, gain 5, latence PipeWire 128/48000 (PIPEWIRE_LATENCY)."
                        color: root.muted
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 12

                        FieldLabel { text: "Gain" }

                        StyledSlider {
                            id: gainSlider
                            Layout.fillWidth: true
                            from: 0.0
                            to: 10.0
                            value: controller.gain
                            onMoved: controller.apply_gain_value(value)
                        }

                        Text {
                            text: gainSlider.value.toFixed(1)
                            color: root.text
                            font.pixelSize: 12
                            horizontalAlignment: Text.AlignRight
                            Layout.preferredWidth: 44
                        }
                    }
                }
            }

            // ── SoundFonts ─────────────────────────────────────────────
            Card {
                implicitHeight: soundfontColumn.implicitHeight + 32

                ColumnLayout {
                    id: soundfontColumn
                    anchors.fill: parent
                    anchors.margins: 16
                    spacing: 10

                    SectionTitle { text: "SoundFonts" }

                    Text {
                        Layout.fillWidth: true
                        text: "Fichiers .sf2 / .sf3 chargés dans FluidSynth. Le SoundFont actif fournit les instruments du clavier."
                        color: root.muted
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }

                    FieldLabel { text: "SoundFont actif" }

                    StyledCombo {
                        id: sfCombo
                        Layout.fillWidth: true
                        model: root.soundfonts
                        currentIndex: controller.active_soundfont
                        onActivated: controller.apply_active_soundfont(index)
                        contentItem: Text {
                            leftPadding: 14
                            rightPadding: 30
                            text: sfCombo.currentIndex >= 0 && sfCombo.currentIndex < root.soundfonts.length ? root.baseName(root.soundfonts[sfCombo.currentIndex]) : ""
                            color: root.text
                            font.pixelSize: 14
                            verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideRight
                        }
                    }

                    Repeater {
                        model: root.soundfonts

                        RowLayout {
                            required property int index
                            required property string modelData
                            Layout.fillWidth: true
                            spacing: 8

                            Rectangle {
                                width: 9
                                height: 9
                                radius: 5
                                color: index === controller.active_soundfont ? root.accent : root.border
                            }

                            Text {
                                Layout.fillWidth: true
                                text: root.baseName(modelData)
                                color: index === controller.active_soundfont ? root.text : root.muted
                                font.pixelSize: 13
                                elide: Text.ElideRight
                            }

                            ActionButton {
                                text: "Utiliser"
                                compact: true
                                visible: index !== controller.active_soundfont
                                onClicked: controller.apply_active_soundfont(index)
                            }

                            ActionButton {
                                text: "Retirer"
                                compact: true
                                danger: true
                                enabled: root.soundfonts.length > 1
                                onClicked: controller.remove_soundfont(index)
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        ActionButton {
                            text: "Ajouter un SoundFont…"
                            compact: true
                            Layout.fillWidth: true
                            onClicked: soundfontDialog.open()
                        }

                        RowLayout {
                            spacing: 6

                            Rectangle {
                                width: 9
                                height: 9
                                radius: 5
                                color: controller.soundfont_ok ? root.accent : root.danger
                            }

                            Text {
                                text: controller.soundfont_ok ? "Chargeable" : "Invalide"
                                color: controller.soundfont_ok ? root.muted : root.danger
                                font.pixelSize: 12
                            }
                        }
                    }

                    TextField {
                        Layout.fillWidth: true
                        text: controller.soundfont_path
                        color: root.text
                        placeholderText: "Chemin d'un fichier .sf2 / .sf3"
                        placeholderTextColor: root.muted
                        font.pixelSize: 13
                        selectByMouse: true
                        leftPadding: 12
                        rightPadding: 12
                        onEditingFinished: controller.set_soundfont(text)
                        background: Rectangle {
                            implicitHeight: 44
                            radius: 12
                            color: root.field
                            border.width: 1
                            border.color: parent.activeFocus ? root.accent : root.border
                        }
                    }
                }
            }

            // ── Instrument ─────────────────────────────────────────────
            Card {
                implicitHeight: instrumentColumn.implicitHeight + 32

                ColumnLayout {
                    id: instrumentColumn
                    anchors.fill: parent
                    anchors.margins: 16
                    spacing: 12

                    SectionTitle { text: "Instrument" }

                    Text {
                        text: "Programme General MIDI par défaut (canal 0)"
                        color: root.muted
                        font.pixelSize: 12
                    }

                    StyledCombo {
                        Layout.fillWidth: true
                        model: root.instrumentNames
                        currentIndex: root.indexOfProgram(controller.program)
                        onActivated: function (index) {
                            if (index >= 0 && index < root.instruments.length)
                                controller.choose_program(root.instruments[index].program)
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: "Un changement de programme envoyé par le clavier reste prioritaire pendant la session."
                        color: root.muted
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        ActionButton {
                            Layout.fillWidth: true
                            text: "Tester l'instrument"
                            primary: true
                            onClicked: controller.play_preview()
                        }

                        ActionButton {
                            Layout.fillWidth: true
                            text: "Arrêter"
                            onClicked: controller.stop_preview()
                        }
                    }
                }
            }

            Text {
                Layout.fillWidth: true
                Layout.topMargin: 4
                text: controller.status_text
                color: root.muted
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            Text {
                Layout.fillWidth: true
                text: "qfluidsynth-mobile 0.1 · FluidSynth + CPAL + ALSA"
                color: root.border
                font.pixelSize: 11
                horizontalAlignment: Text.AlignHCenter
            }
        }
    }

    FileDialog {
        id: soundfontDialog
        title: "Choisir un SoundFont"
        nameFilters: ["SoundFonts (*.sf2 *.sf3)", "Tous les fichiers (*)"]
        onAccepted: controller.set_soundfont(selectedFile.toString())
    }
}
