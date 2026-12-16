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

    property int currentTab: 0
    readonly property var instruments: {
        try { var p = JSON.parse(controller.instruments_json || "[]"); return p instanceof Array ? p : [] } catch (e) { return [] }
    }
    readonly property var sampleRates: [44100, 48000, 88200, 96000]
    readonly property var bufferSizes: [64, 128, 256, 512, 1024]
    readonly property real latencyMs: controller.sample_rate > 0
        ? controller.buffer_frames * 1000.0 / controller.sample_rate
        : 0
    readonly property var instrumentNames: instruments.map(function (item) {
        return item.name
    })
    // Presets par banque exposée dans l'interface : 0 mélodique, 9 rythmes,
    // 128 batterie/effets. Un SoundFont sans banque 9 ou 128 masque le
    // menu correspondant plutôt que de le laisser vide.
    readonly property var rhythmPresets: instruments.filter(function (item) {
        return item.bank === 9
    })
    readonly property var drumPresets: instruments.filter(function (item) {
        return item.bank === 128
    })
    readonly property var rhythmNames: rhythmPresets.map(function (item) {
        return item.name
    })
    readonly property var drumNames: drumPresets.map(function (item) {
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
    readonly property var fxPresets: {
        try { var p = JSON.parse(controller.fx_presets_json || "[]"); return p instanceof Array ? p : [] } catch (e) { return [] }
    }
    readonly property var customPresets: {
        try { var p = JSON.parse(controller.custom_presets_json || "[]"); return p instanceof Array ? p : [] } catch (e) { return [] }
    }
    // Fiche du clavier connecté pour le popup « Info » : nom, modèle,
    // identifiant, transport, nombre de touches et fonctions. Vide tant
    // que le bouton n'a pas été pressé (et grisé quand déconnecté).
    readonly property var keyboardInfo: {
        try { var p = JSON.parse(controller.keyboard_info_json || "{}"); return p instanceof Object ? p : {} } catch (e) { return {} }
    }
    // Un statut qui contient de quoi alerter (échec, clavier absent) allume la
    // pastille en ambre plutôt qu'en teal.
    readonly property bool statusWarns: /✗|non détecté|impossible|échou|perdu|muet/.test(controller.status_text)
    // Le statut est une information fugace : il s'efface après quelques
    // secondes pour rendre la place aux cartes. La jauge négative de la
    // bulle commence à 100 % et se vide linéairement jusqu'à 0 ; à 0, la
    // bulle disparaît. Vaut pour tous les messages, avertissements compris.
    readonly property int statusLifetime: 6
    readonly property string statusMessage: controller.status_text
    property bool statusVisible: statusMessage !== ""
    property real statusGauge: 1
    property real statusShownAt: 0
    readonly property bool statusCountdown: statusVisible

    // `status_seq` change à chaque message, y compris quand le texte est
    // identique au précédent : la barre réapparaît et le délai repart, alors
    // que `status_text`, lui, n'émet aucune notification dans ce cas.
    function showStatus() {
        statusTick.stop()
        root.statusVisible = root.statusMessage !== ""
        if (root.statusVisible) {
            root.statusShownAt = Date.now()
            root.statusGauge = 1
            statusTick.start()
        } else {
            root.statusGauge = 0
        }
    }

    // `status_seq` appartient au contrôleur : on l'écoute via Connections.
    Connections {
        target: controller
        function onStatus_seqChanged() { root.showStatus() }
        function onStatus_textChanged() { root.showStatus() }
    }

    // Jauge négative pilotée par l'horloge : elle part de 100 % à
    // l'affichage et diminue linéairement jusqu'à 0 en `statusLifetime`
    // secondes, puis la bulle disparaît. Une minuterie plutôt qu'une
    // NumberAnimation, qui restait bloquée à 100 % dans l'application.
    Timer {
        id: statusTick
        interval: 50
        repeat: true
        onTriggered: {
            var elapsed = (Date.now() - root.statusShownAt) / 1000
            var remaining = 1 - elapsed / root.statusLifetime
            if (remaining <= 0) {
                root.statusGauge = 0
                root.statusVisible = false
                statusTick.stop()
            } else {
                root.statusGauge = remaining
            }
        }
    }
    readonly property var playedNotes: {
        try { var p = JSON.parse(controller.notes_json || "[]"); return p instanceof Array ? p : [] } catch (e) { return [] }
    }
    readonly property string playedLabel: {
        if (playedNotes.length === 0)
            return "Aucune note tenue."
        var sorted = playedNotes.slice().sort(function (a, b) { return a - b })
        return sorted.map(function (note) { return root.noteName(note) }).join(" · ")
    }
    readonly property var interpLabels: ["Aucune", "Linéaire", "4e ordre", "7e ordre"]
    readonly property var interpValues: [0, 1, 4, 7]

    function interpIndex(method) {
        var index = interpValues.indexOf(method)
        return index < 0 ? 2 : index
    }

    function indexOfProgram(program) {
        for (var i = 0; i < instruments.length; ++i) {
            if (instruments[i].program === program && instruments[i].bank === 0)
                return i
        }
        return 0
    }

    function indexInBank(bank, program) {
        var list = bank === 9 ? rhythmPresets : bank === 128 ? drumPresets : []
        for (var i = 0; i < list.length; ++i) {
            if (list[i].program === program)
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

    // Nom français d'une note MIDI : 60 devient « Do4 ».
    function noteName(note) {
        var names = ["Do", "Do♯", "Ré", "Ré♯", "Mi", "Fa", "Fa♯", "Sol", "Sol♯", "La", "La♯", "Si"]
        return names[note % 12] + (Math.floor(note / 12) - 1)
    }

    MidiController {
        id: controller
    }

    // Rafraîchit les compteurs (voix actives, underruns) sans bloquer l'audio.
    Timer {
        interval: 800
        running: root.visible
        repeat: true
        onTriggered: {
            controller.refresh_audio_stats()
            controller.poll_device_changes()
        }
    }

    // Suit les touches enfoncées pour le clavier visuel : 30 ms donnent une
    // réponse immédiate, et le pont ne publie que sur changement réel. Le
    // clavier vit dans le premier onglet, c'est lui qu'on interroge.
    Timer {
        interval: 30
        running: root.visible && root.currentTab === 0
        repeat: true
        onTriggered: controller.refresh_notes()
    }

    Component.onCompleted: {
        // Le statut initial (ex. clavier non détecté) doit aussi se vider
        // dès l'ouverture : showStatus() est ensuite relancé à chaque
        // changement de statut.
        root.showStatus()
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

    // Petite pastille d'état : clavier, latence, voix. Lisible d'un coup d'œil
    // là où un paragraphe explicatif demandait de tout lire.
    component StatusChip: Rectangle {
        id: chip
        property string text: ""
        property bool ok: true
        implicitWidth: chipRow.implicitWidth + 20
        implicitHeight: 26
        radius: 13
        color: root.surfaceAlt
        border.width: 1
        border.color: root.border
        RowLayout {
            id: chipRow
            anchors.centerIn: parent
            spacing: 6
            Rectangle {
                width: 7
                height: 7
                radius: 4
                color: chip.ok ? root.accent : root.warning
            }
            Text {
                text: chip.text
                color: chip.ok ? root.text : root.warning
                font.pixelSize: 11
                elide: Text.ElideRight
                Layout.maximumWidth: 150
            }
        }
    }

    // Clavier de 88 touches (A0–C8) : chaque note reçue allume sa touche, ce
    // qui montre d'un coup d'œil la note et sa hauteur sur toute l'étendue.
    // Les touches répondent au pointeur : cliquer joue la note, glisser d'une
    // touche à l'autre enchaîne les notes comme sur un vrai clavier.
    component PianoKeyboard: Item {
        id: piano

        property var notes: []
        property int lowestNote: 21   // A0
        property int highestNote: 108 // C8
        property bool playable: true

        signal notePressed(int note)
        signal noteReleased(int note)

        implicitHeight: 92
        readonly property real whiteWidth: width / 52
        readonly property real blackWidth: Math.max(3, whiteWidth * 0.62)
        readonly property var allKeys: {
            var keys = []
            var white = 0
            for (var note = piano.lowestNote; note <= piano.highestNote; ++note) {
                var semitone = note % 12
                var black = semitone === 1 || semitone === 3 || semitone === 6
                    || semitone === 8 || semitone === 10
                keys.push({ note: note, black: black, whiteBefore: white })
                if (!black)
                    white += 1
            }
            return keys
        }
        readonly property var whiteKeys: allKeys.filter(function (key) { return !key.black })
        readonly property var blackKeys: allKeys.filter(function (key) { return key.black })

        function isDown(note) {
            return notes.indexOf(note) >= 0
        }

        // Touche sous le pointeur : les noires passent devant les blanches,
        // mais seulement sur leur hauteur réelle en haut du clavier.
        function noteAt(px, py) {
            var x = Math.max(0, Math.min(px, width - 0.01))
            if (py <= height * 0.62) {
                for (var i = 0; i < blackKeys.length; ++i) {
                    var left = blackKeys[i].whiteBefore * whiteWidth - blackWidth / 2
                    if (x >= left && x <= left + blackWidth)
                        return blackKeys[i].note
                }
            }
            var index = Math.floor(x / whiteWidth)
            return index >= 0 && index < whiteKeys.length ? whiteKeys[index].note : -1
        }

        Repeater {
            model: piano.whiteKeys
            delegate: Rectangle {
                x: modelData.whiteBefore * piano.whiteWidth
                width: piano.whiteWidth - 1
                height: piano.height
                color: piano.isDown(modelData.note) ? root.accent : "#d7e0ec"
            }
        }

        Repeater {
            model: piano.blackKeys
            delegate: Rectangle {
                x: modelData.whiteBefore * piano.whiteWidth - piano.blackWidth / 2
                width: piano.blackWidth
                height: piano.height * 0.62
                radius: 2
                color: piano.isDown(modelData.note) ? root.accent : "#0a0d13"
                border.width: 1
                border.color: piano.isDown(modelData.note) ? root.accent : root.border
            }
        }

        // Une seule zone de saisie pour tout le clavier : le glissando se fait
        // en suivant le pointeur, et `preventStealing` évite que le Flickable
        // confisque le geste pour faire défiler la page.
        MouseArea {
            id: pointer

            anchors.fill: parent
            enabled: piano.playable
            acceptedButtons: Qt.LeftButton
            preventStealing: true
            cursorShape: piano.playable ? Qt.PointingHandCursor : Qt.ArrowCursor
            property int held: -1

            function strike(px, py) {
                var note = piano.noteAt(px, py)
                if (note === held)
                    return
                releaseHeld()
                if (note >= 0) {
                    held = note
                    piano.notePressed(note)
                }
            }

            function releaseHeld() {
                if (held < 0)
                    return
                piano.noteReleased(held)
                held = -1
            }

            onPressed: (mouse) => strike(mouse.x, mouse.y)
            onPositionChanged: (mouse) => {
                if (pressed)
                    strike(mouse.x, mouse.y)
            }
            onReleased: releaseHeld()
            onCanceled: releaseHeld()
            Component.onDestruction: releaseHeld()
        }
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

    // Interrupteur lisible d'un coup d'œil : le style Basic dessine la piste
    // active avec `palette.dark`, ici la couleur du fond, d'où un « on »
    // invisible. Piste teal quand il est actif, bouton qui glisse à droite.
    component StyledSwitch: Switch {
        id: toggle

        implicitWidth: 52
        implicitHeight: 30
        padding: 0

        background: Rectangle {
            y: (toggle.height - height) / 2
            width: toggle.width
            height: 30
            radius: height / 2
            color: toggle.checked ? root.accent : root.field
            border.width: 1
            border.color: toggle.checked ? root.accent : root.border
            Behavior on color { ColorAnimation { duration: 120 } }
        }

        indicator: Rectangle {
            x: toggle.checked ? toggle.width - width - 3 : 3
            y: (toggle.height - height) / 2
            width: 24
            height: 24
            radius: height / 2
            color: toggle.checked ? root.bg : root.text
            border.width: toggle.checked ? 0 : 1
            border.color: root.border
            Behavior on x { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
        }
    }

    // ── Onglets ────────────────────────────────────────────────────────
    component TabButton: Rectangle {
        id: tabButton
        property alias text: tabLabel.text
        property bool selected: false
        signal clicked()
        implicitWidth: tabLabel.implicitWidth + 36
        implicitHeight: 42
        radius: height / 2
        color: tabButton.selected ? root.accent : root.surfaceAlt
        border.width: tabButton.selected ? 0 : 1
        border.color: root.border
        Text {
            id: tabLabel
            anchors.centerIn: parent
            color: tabButton.selected ? root.accentText : root.text
            font.pixelSize: 14
            font.bold: true
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: tabButton.clicked()
        }
    }

    component FxSliderRow: RowLayout {
        id: fxRow
        property string label: ""
        property real from: 0
        property real to: 1
        property real stepSize: 0
        property var snapMode: 0
        property real value: 0
        property int decimals: 2
        signal slid(real value)
        spacing: 10
        FieldLabel { text: fxRow.label; Layout.preferredWidth: 118 }
        StyledSlider {
            Layout.fillWidth: true
            from: fxRow.from
            to: fxRow.to
            stepSize: fxRow.stepSize
            snapMode: fxRow.snapMode
            value: fxRow.value
            onMoved: fxRow.slid(value)
            // Les réglages s'appliquent en direct, mais le fichier de
            // configuration n'est écrit qu'au relâchement du curseur.
            onPressedChanged: if (!pressed) controller.flush_settings()
        }
        Text {
            text: fxRow.value.toFixed(fxRow.decimals)
            color: root.text
            font.pixelSize: 12
            horizontalAlignment: Text.AlignRight
            Layout.preferredWidth: 48
        }
    }

    component FxSwitchRow: RowLayout {
        id: fxSwitchRow
        property string label: ""
        property string hint: ""
        property bool checked: false
        signal toggledFx(bool checked)
        spacing: 12
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Text { text: fxSwitchRow.label; color: root.text; font.pixelSize: 15; font.bold: true }
            Text {
                visible: fxSwitchRow.hint !== ""
                Layout.fillWidth: true
                text: fxSwitchRow.hint
                color: root.muted
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }
        }
        Item { Layout.fillWidth: true }

        StyledSwitch {
            checked: fxSwitchRow.checked
            onToggled: {
                fxSwitchRow.toggledFx(checked)
                controller.flush_settings()
            }
        }
    }

    // ── En-tête + onglets ──────────────────────────────────────────────
    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 16
        spacing: 12

        ColumnLayout {
            Layout.fillWidth: true
            Layout.topMargin: 6
            spacing: 3

            Text {
                text: "qfluidsynth-mobile"
                color: root.text
                font.pixelSize: 26
                font.bold: true
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 4
                spacing: 8

                StatusChip {
                    text: controller.midi_connected
                        ? (controller.midi_input_label !== "" ? controller.midi_input_label : "Clavier connecté")
                        : (controller.midi_input !== "" ? "Clavier déconnecté" : "Aucun clavier")
                    ok: controller.midi_connected
                }

                StatusChip {
                    text: root.latencyMs.toFixed(1) + " ms"
                    ok: root.latencyMs <= 12
                }

                StatusChip {
                    text: controller.active_voices + " voix"
                    ok: controller.underruns === 0
                }

                StatusChip {
                    text: "Pédale"
                    ok: controller.sustain
                }

                Item { Layout.fillWidth: true }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            TabButton { text: "Clavier MIDI"; Layout.fillWidth: true; selected: root.currentTab === 0; onClicked: root.currentTab = 0 }
            TabButton { text: "FluidSynth"; Layout.fillWidth: true; selected: root.currentTab === 1; onClicked: root.currentTab = 1 }
            TabButton { text: "SoundFonts"; Layout.fillWidth: true; selected: root.currentTab === 2; onClicked: root.currentTab = 2 }
        }

        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: root.currentTab

            // ── Onglet 0 : clavier MIDI (page existante) ─────────────
            Flickable {
                Layout.fillWidth: true
                Layout.fillHeight: true
                contentWidth: width
                contentHeight: midiPage.implicitHeight + 24
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                ColumnLayout {
                    id: midiPage
                    x: 0
                    y: 4
                    width: parent.width
                    spacing: 12

                    // ── Clavier visuel ─────────────────────────────────────────
                    Card {
                        implicitHeight: visualColumn.implicitHeight + 32

                        ColumnLayout {
                            id: visualColumn
                            anchors.fill: parent
                            anchors.margins: 16
                            spacing: 10

                            SectionTitle { text: "Notes jouées" }

                            Text {
                                Layout.fillWidth: true
                                text: "Touches tenues, et jouables à la souris."
                                color: root.muted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8

                                Rectangle {
                                    Layout.fillWidth: true
                                    implicitHeight: piano.implicitHeight + 16
                                    radius: 10
                                    color: root.bg
                                    border.width: 1
                                    border.color: root.border

                                    PianoKeyboard {
                                        id: piano
                                        anchors.fill: parent
                                        anchors.margins: 8
                                        notes: root.playedNotes
                                        onNotePressed: function (note) { controller.play_note(note, 100) }
                                        onNoteReleased: function (note) { controller.release_note(note) }
                                    }
                                }

                                // Petite jauge verticale : niveau de la
                                // pédale de sustain (CC 64, 0 à 127).
                                ColumnLayout {
                                    spacing: 4
                                    Layout.alignment: Qt.AlignBottom

                                    Rectangle {
                                        width: 14
                                        implicitHeight: piano.implicitHeight + 16
                                        radius: 7
                                        color: root.bg
                                        border.width: 1
                                        border.color: root.border

                                        Rectangle {
                                            anchors.bottom: parent.bottom
                                            anchors.horizontalCenter: parent.horizontalCenter
                                            anchors.bottomMargin: 2
                                            width: parent.width - 4
                                            height: Math.max(0, (parent.height - 4) * (controller.pedal_value / 127.0))
                                            radius: 5
                                            color: controller.pedal_value >= 64 ? root.accent : root.muted
                                        }
                                    }

                                    Text {
                                        text: "Péd."
                                        color: root.muted
                                        font.pixelSize: 9
                                        Layout.alignment: Qt.AlignHCenter
                                    }
                                }
                            }

                            Text {
                                Layout.fillWidth: true
                                text: root.playedNotes.length === 0
                                      ? "Aucune note tenue — jouez au clavier ou à la souris."
                                      : root.playedLabel
                                color: root.playedNotes.length === 0 ? root.muted : root.accent
                                font.pixelSize: 12
                                elide: Text.ElideRight
                            }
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
                                text: "Notes, vélocité et changements de programme lus en temps réel."
                                color: root.muted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }

                            FieldLabel { text: "Entrée MIDI" }

                            StyledCombo {
                                id: midiCombo
                                Layout.fillWidth: true
                                textRole: "label"
                                valueRole: "id"
                                model: root.midiInputs
                                currentIndex: root.midiIndex()
                                contentItem: Text {
                                    leftPadding: 14
                                    rightPadding: 30
                                    text: midiCombo.currentIndex >= 0 ? midiCombo.displayText : "Aucun clavier détecté"
                                    color: midiCombo.currentIndex >= 0 ? root.text : root.muted
                                    font: midiCombo.font
                                    verticalAlignment: Text.AlignVCenter
                                    elide: Text.ElideRight
                                }
                            }

                            Text {
                                visible: root.midiInputs.length === 0
                                Layout.fillWidth: true
                                text: controller.auto_reconnect
                                    ? "Branchez le clavier USB : il est repris automatiquement."
                                    : "Branchez le clavier USB puis cliquez sur Connecter."
                                color: root.warning
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }

                            ActionButton {
                                text: "Rafraîchir les périphériques"
                                compact: true
                                onClicked: controller.refresh_devices()
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10

                                ActionButton {
                                    Layout.fillWidth: true
                                    text: "Connecter"
                                    primary: true
                                    enabled: !controller.midi_connected && midiCombo.currentValue !== "" && midiCombo.currentValue !== undefined
                                    onClicked: controller.apply_midi_input(midiCombo.currentValue)
                                }

                                ActionButton {
                                    Layout.fillWidth: true
                                    text: "Déconnecter"
                                    danger: true
                                    enabled: controller.midi_connected
                                    onClicked: controller.disconnect_midi()
                                }

                                ActionButton {
                                    Layout.fillWidth: true
                                    text: "ℹ Info"
                                    enabled: controller.midi_connected
                                    onClicked: {
                                        controller.request_keyboard_info()
                                        keyboardInfoPopup.open()
                                    }
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 12

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2

                                    Text {
                                        text: "Reconnexion automatique"
                                        color: root.text
                                        font.pixelSize: 15
                                        font.bold: true
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: "Reprend le clavier sélectionné s'il est débranché puis rebranché. Sans effet au démarrage : l'application ne se connecte jamais seule à l'ouverture."
                                        color: root.muted
                                        font.pixelSize: 12
                                        wrapMode: Text.WordWrap
                                    }
                                }

                                StyledSwitch {
                                    checked: controller.auto_reconnect
                                    onToggled: controller.apply_auto_reconnect(checked)
                                }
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
                                    opacity: controller.midi_connected ? 1 : 0.35

                                    Text {
                                        text: "Local control"
                                        color: root.text
                                        font.pixelSize: 15
                                        font.bold: true
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: "Activé (par défaut) : le clavier garde aussi son son direct. Coupé : seul FluidSynth sonne."
                                        color: root.muted
                                        font.pixelSize: 12
                                        wrapMode: Text.WordWrap
                                    }
                                }

                                StyledSwitch {
                                    checked: controller.local_control
                                    enabled: controller.midi_connected
                                    opacity: controller.midi_connected ? 1 : 0.35
                                    onToggled: {
                                        if (!controller.midi_connected) {
                                            checked = controller.local_control
                                            return
                                        }
                                        controller.apply_local_control(checked)
                                        // Si l'envoi échoue, l'état retenu n'est pas
                                        // celui demandé : on recale l'affichage.
                                        checked = controller.local_control
                                    }
                                }
                            }

                            ActionButton {
                                Layout.fillWidth: true
                                text: "Rétablir le clavier (Local On)"
                                enabled: controller.midi_connected
                                onClicked: controller.restore_keyboard()
                            }

                            Text {
                                Layout.fillWidth: true
                                text: "Clavier muet après un changement de Local control ? Cette action le remet en service sans redémarrer."
                                color: root.muted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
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
                                text: "Vide = sortie du système (PipeWire / PulseAudio / ALSA)."
                                color: root.muted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 12

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 4
                                    FieldLabel { text: "Echantillonnage" }
                                    StyledCombo {
                                        Layout.fillWidth: true
                                        model: root.sampleRates
                                        currentIndex: Math.max(0, root.sampleRates.indexOf(controller.sample_rate))
                                        onActivated: controller.apply_sample_rate(root.sampleRates[currentIndex])
                                    }
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 4
                                    FieldLabel { text: "Tampon (échantillons)" }
                                    StyledCombo {
                                        Layout.fillWidth: true
                                        model: root.bufferSizes
                                        currentIndex: Math.max(0, root.bufferSizes.indexOf(controller.buffer_frames))
                                        onActivated: controller.apply_buffer_frames(root.bufferSizes[currentIndex])
                                    }
                                }
                            }

                            Text {
                                Layout.fillWidth: true
                                text: "Latence visée : " + root.latencyMs.toFixed(1) + " ms ("
                                      + controller.buffer_frames + " échantillons à "
                                      + controller.sample_rate + " Hz). Plus petit = plus réactif, "
                                      + "mais risque de craquements."
                                color: root.latencyMs > 12 ? root.warning : root.muted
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
                                    onPressedChanged: if (!pressed) controller.flush_settings()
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

                }

            }

            // ── Onglet 1 : FluidSynth (effets + paramètres, façon qsynth) ──
            Flickable {
                Layout.fillWidth: true
                Layout.fillHeight: true
                contentWidth: width
                contentHeight: fxPage.implicitHeight + 24
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                ColumnLayout {
                    id: fxPage
                    x: 0
                    y: 4
                    width: parent.width
                    spacing: 12

                    // ── Préréglages d'effets ────────────────────────────
                    Card {
                        implicitHeight: fxPresetColumn.implicitHeight + 32
                        ColumnLayout {
                            id: fxPresetColumn
                            anchors.fill: parent
                            anchors.margins: 16
                            spacing: 10
                            SectionTitle { text: "Préréglages" }
                            Text {
                                Layout.fillWidth: true
                                text: "Applique un jeu d'effets complet ; les curseurs restent modifiables."
                                color: root.muted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8
                                Repeater {
                                    model: root.fxPresets
                                    ActionButton {
                                        required property var modelData
                                        required property int index
                                        text: modelData.name
                                        compact: true
                                        Layout.fillWidth: true
                                        onClicked: controller.apply_fx_preset(index)
                                    }
                                }
                            }

                            Rectangle {
                                Layout.fillWidth: true
                                height: 1
                                color: root.border
                            }

                            Text {
                                Layout.fillWidth: true
                                text: "Enregistrez le réglage courant sous un nom, conservé entre les sessions."
                                color: root.muted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8
                                TextField {
                                    id: presetNameField
                                    Layout.fillWidth: true
                                    placeholderText: "Nom du preset"
                                    color: root.text
                                    placeholderTextColor: root.muted
                                    font.pixelSize: 13
                                    selectByMouse: true
                                    leftPadding: 12
                                    rightPadding: 12
                                    background: Rectangle {
                                        implicitHeight: 42
                                        radius: 12
                                        color: root.field
                                        border.width: 1
                                        border.color: parent.activeFocus ? root.accent : root.border
                                    }
                                }
                                ActionButton {
                                    text: "Enregistrer"
                                    compact: true
                                    onClicked: {
                                        controller.save_custom_preset(presetNameField.text)
                                        presetNameField.text = ""
                                    }
                                }
                            }

                            Text {
                                visible: root.customPresets.length === 0
                                Layout.fillWidth: true
                                text: "Aucun preset personnel enregistré."
                                color: root.muted
                                font.pixelSize: 12
                            }

                            Repeater {
                                model: root.customPresets
                                RowLayout {
                                    required property var modelData
                                    required property int index
                                    Layout.fillWidth: true
                                    spacing: 8
                                    Text {
                                        Layout.fillWidth: true
                                        text: modelData.name
                                        color: root.text
                                        font.pixelSize: 13
                                        elide: Text.ElideRight
                                    }
                                    ActionButton {
                                        text: "Appliquer"
                                        compact: true
                                        onClicked: controller.apply_custom_preset(index)
                                    }
                                    ActionButton {
                                        text: "×"
                                        compact: true
                                        danger: true
                                        onClicked: controller.delete_custom_preset(index)
                                    }
                                }
                            }
                        }
                    }

                    Card {
                        implicitHeight: fxReverbColumn.implicitHeight + 32
                        ColumnLayout {
                            id: fxReverbColumn
                            anchors.fill: parent
                            anchors.margins: 16
                            spacing: 10
                            SectionTitle { text: "Réverbération" }
                            Text {
                                Layout.fillWidth: true
                                text: "Réverbération FluidSynth en temps réel. Coupée par défaut."
                                color: root.muted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                            FxSwitchRow {
                                Layout.fillWidth: true
                                label: "Réverbération activée"
                                checked: controller.reverb_on
                                onToggledFx: function (checked) { controller.reverb_on = checked; controller.apply_fx_options() }
                            }
                            FxSliderRow { label: "Taille de la pièce"; from: 0; to: 1; value: controller.reverb_room_size; decimals: 2; onSlid: function (v) { controller.reverb_room_size = v; controller.apply_fx_options() } }
                            FxSliderRow { label: "Amortissement"; from: 0; to: 1; value: controller.reverb_damp; decimals: 2; onSlid: function (v) { controller.reverb_damp = v; controller.apply_fx_options() } }
                            FxSliderRow { label: "Niveau"; from: 0; to: 1; value: controller.reverb_level; decimals: 2; onSlid: function (v) { controller.reverb_level = v; controller.apply_fx_options() } }
                            FxSliderRow { label: "Largeur stéréo"; from: 0; to: 100; value: controller.reverb_width; decimals: 1; onSlid: function (v) { controller.reverb_width = v; controller.apply_fx_options() } }
                        }
                    }

                    Card {
                        implicitHeight: fxChorusColumn.implicitHeight + 32
                        ColumnLayout {
                            id: fxChorusColumn
                            anchors.fill: parent
                            anchors.margins: 16
                            spacing: 10
                            SectionTitle { text: "Chorus" }
                            FxSwitchRow {
                                Layout.fillWidth: true
                                label: "Chorus activé"
                                checked: controller.chorus_on
                                onToggledFx: function (checked) { controller.chorus_on = checked; controller.apply_fx_options() }
                            }
                            FxSliderRow { label: "Voix"; from: 0; to: 99; stepSize: 1; snapMode: Slider.SnapAlways; value: controller.chorus_nr; decimals: 0; onSlid: function (v) { controller.chorus_nr = Math.round(v); controller.apply_fx_options() } }
                            FxSliderRow { label: "Niveau"; from: 0; to: 10; value: controller.chorus_level; decimals: 2; onSlid: function (v) { controller.chorus_level = v; controller.apply_fx_options() } }
                            FxSliderRow { label: "Vitesse (Hz)"; from: 0.1; to: 5; value: controller.chorus_speed; decimals: 2; onSlid: function (v) { controller.chorus_speed = v; controller.apply_fx_options() } }
                            FxSliderRow { label: "Profondeur"; from: 0; to: 256; value: controller.chorus_depth; decimals: 2; onSlid: function (v) { controller.chorus_depth = v; controller.apply_fx_options() } }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10
                                FieldLabel { text: "Type de modulation"; Layout.preferredWidth: 118 }
                                StyledCombo {
                                    Layout.fillWidth: true
                                    model: ["Sinusoïde", "Triangle"]
                                    currentIndex: controller.chorus_type
                                    onActivated: function (index) { controller.chorus_type = index; controller.apply_fx_options() }
                                }
                            }
                        }
                    }

                    Card {
                        implicitHeight: fxSynthColumn.implicitHeight + 32
                        ColumnLayout {
                            id: fxSynthColumn
                            anchors.fill: parent
                            anchors.margins: 16
                            spacing: 10
                            SectionTitle { text: "Synthétiseur" }
                            Text {
                                Layout.fillWidth: true
                                text: "Paramètres globaux appliqués en temps réel ; gain et sortie restent dans l'onglet Clavier MIDI."
                                color: root.muted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                            FxSliderRow { label: "Polyphonie"; from: 1; to: 1024; stepSize: 1; snapMode: Slider.SnapAlways; value: controller.polyphony; decimals: 0; onSlid: function (v) { controller.polyphony = Math.round(v); controller.apply_fx_options() } }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10
                                FieldLabel { text: "Interpolation"; Layout.preferredWidth: 118 }
                                StyledCombo {
                                    Layout.fillWidth: true
                                    model: root.interpLabels
                                    currentIndex: root.interpIndex(controller.interp_method)
                                    onActivated: controller.apply_interp_method(root.interpValues[currentIndex])
                                }
                            }

                            FxSliderRow { label: "Threads FluidSynth"; from: 1; to: 16; stepSize: 1; snapMode: Slider.SnapAlways; value: controller.cpu_cores; decimals: 0; onSlid: function (v) { controller.apply_cpu_cores(Math.round(v)) } }

                            Rectangle {
                                Layout.fillWidth: true
                                height: 1
                                color: root.border
                            }

                            Text {
                                Layout.fillWidth: true
                                text: "Voix actives : " + controller.active_voices
                                      + " (pic " + controller.peak_voices + " sur " + controller.polyphony + ")"
                                      + " · défauts de tampon : " + controller.underruns
                                color: controller.underruns > 0 ? root.warning : root.muted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }

                            Text {
                                Layout.fillWidth: true
                                text: controller.underruns > 0
                                    ? "Défauts de tampon : augmentez le tampon, ou réduisez polyphonie et effets."
                                    : "Aucun défaut de tampon. Si le son craque, augmentez le tampon."
                                color: controller.underruns > 0 ? root.warning : root.muted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10
                                ActionButton { text: "Tester l'instrument"; primary: true; Layout.fillWidth: true; onClicked: controller.play_preview() }
                                ActionButton { text: "Arrêter"; Layout.fillWidth: true; onClicked: controller.stop_preview() }
                            }
                        }
                    }
                }
            }

            // ── Onglet 2 : SoundFonts & instruments ───────────────────────
            Flickable {
                Layout.fillWidth: true
                Layout.fillHeight: true
                contentWidth: width
                contentHeight: soundfontPage.implicitHeight + 24
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                ColumnLayout {
                    id: soundfontPage
                    x: 0
                    y: 4
                    width: parent.width
                    spacing: 12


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
                                text: "Le SoundFont actif fournit les instruments du clavier."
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
                                text: "Programme par défaut du canal 0 : instrument (banque 0), rythme (banque 9) ou kit batterie/effets (banque 128) du SoundFont actif."
                                color: root.muted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                                Layout.fillWidth: true
                            }

                            FieldLabel { text: "Instrument" }
                            StyledCombo {
                                Layout.fillWidth: true
                                model: root.instrumentNames
                                currentIndex: controller.bank === 0
                                    ? root.indexOfProgram(controller.program)
                                    : 0
                                onActivated: function (index) {
                                    if (index >= 0 && index < root.instruments.length)
                                        controller.choose_program(0, root.instruments[index].program)
                                }
                            }

                            FieldLabel {
                                text: "Rythmes (banque 9)"
                                visible: root.rhythmPresets.length > 0
                            }
                            StyledCombo {
                                Layout.fillWidth: true
                                visible: root.rhythmPresets.length > 0
                                model: root.rhythmNames
                                currentIndex: controller.bank === 9
                                    ? root.indexInBank(9, controller.program)
                                    : 0
                                onActivated: function (index) {
                                    if (index >= 0 && index < root.rhythmPresets.length)
                                        controller.choose_program(9, root.rhythmPresets[index].program)
                                }
                            }

                            FieldLabel {
                                text: "Batterie / effets sonores (banque 128)"
                                visible: root.drumPresets.length > 0
                            }
                            StyledCombo {
                                Layout.fillWidth: true
                                visible: root.drumPresets.length > 0
                                model: root.drumNames
                                currentIndex: controller.bank === 128
                                    ? root.indexInBank(128, controller.program)
                                    : 0
                                onActivated: function (index) {
                                    if (index >= 0 && index < root.drumPresets.length)
                                        controller.choose_program(128, root.drumPresets[index].program)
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
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            visible: root.statusVisible
            implicitHeight: bubbleColumn.implicitHeight + 16
            radius: 14
            color: root.surfaceAlt
            border.width: 1
            border.color: root.border
            clip: true

            ColumnLayout {
                id: bubbleColumn
                anchors.fill: parent
                spacing: 0

                RowLayout {
                    id: statusRow
                    Layout.fillWidth: true
                    Layout.leftMargin: 14
                    Layout.rightMargin: 14
                    Layout.topMargin: 8
                    spacing: 10

                    Rectangle {
                        width: 7
                        height: 7
                        radius: 4
                        color: root.statusWarns ? root.warning : root.accent
                    }

                    Text {
                        Layout.fillWidth: true
                        text: controller.status_text
                        color: root.statusWarns ? root.warning : root.muted
                        font.pixelSize: 11
                        wrapMode: Text.WordWrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                    }
                }

                // Jauge négative façon notification KDE : elle se vide de
                // droite à gauche ; à 0, le Timer masque la bulle.
                Item {
                    visible: root.statusCountdown
                    Layout.fillWidth: true
                    height: 12

                    Rectangle {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: 4
                        height: 2
                        radius: 1
                        color: root.border
                    }

                    Rectangle {
                        anchors.left: parent.left
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: 4
                        width: parent.width * Math.max(0, Math.min(1, root.statusGauge))
                        height: 2
                        radius: 1
                        color: root.statusWarns ? root.warning : root.accent
                    }
                }
            }
        }
    }

    // Popup « Info » du clavier : fiche complète (nom, modèle,
    // identifiant, transport, nombre de touches, fonctions utilisées).
    // Grisé via le bouton quand déconnecté ; le contenu est interrogé
    // au moment de l'ouverture.
    Popup {
        id: keyboardInfoPopup

        anchors.centerIn: parent
        width: Math.min(root.width - 40, 420)
        height: Math.min(root.height - 80, 760)
        modal: true
        focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        padding: 0

        background: Rectangle {
            radius: 18
            color: root.surface
            border.width: 1
            border.color: root.border
        }

        contentItem: ScrollView {
            id: keyboardInfoScroll
            clip: true
            contentWidth: availableWidth
            contentHeight: keyboardInfoColumn.implicitHeight
            ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

            ColumnLayout {
                id: keyboardInfoColumn
                width: keyboardInfoScroll.availableWidth
                spacing: 0

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.margins: 18
                    spacing: 10

                Text {
                    Layout.fillWidth: true
                    text: "Informations du clavier"
                    color: root.text
                    font.pixelSize: 17
                    font.bold: true
                }

                Repeater {
                    model: [
                        { label: "Nom", value: root.keyboardInfo.name || "—" },
                        { label: "Modèle", value: root.keyboardInfo.model || "—" },
                        { label: "Identifiant", value: root.keyboardInfo.id || "—" },
                        { label: "Transport", value: root.keyboardInfo.transport || "—" },
                        { label: "Touches", value: root.keyboardInfo.keys || "—" },
                        { label: "Réponse SysEx Yamaha", value: root.keyboardInfo.sysex ? "Oui (Device Inquiry)" : "Non" }
                    ]
                    delegate: RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        Text {
                            text: modelData.label
                            color: root.muted
                            font.pixelSize: 12
                            Layout.preferredWidth: 130
                        }

                        Text {
                            Layout.fillWidth: true
                            text: modelData.value
                            color: root.text
                            font.pixelSize: 13
                            wrapMode: Text.WordWrap
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    height: 1
                    color: root.border
                }

                Text {
                    text: "Bus USB"
                    color: root.text
                    font.pixelSize: 14
                    font.bold: true
                }

                Repeater {
                    model: [
                        { label: "Fabricant", value: (root.keyboardInfo.usb && root.keyboardInfo.usb.manufacturer) || "Non communiqué" },
                        { label: "Produit", value: (root.keyboardInfo.usb && root.keyboardInfo.usb.product) || "Non communiqué" },
                        { label: "Identifiant USB", value: (root.keyboardInfo.usb && root.keyboardInfo.usb.id) || "Non communiqué" },
                        { label: "Numéro de série", value: (root.keyboardInfo.usb && root.keyboardInfo.usb.serial) || "Non communiqué" },
                        { label: "Version", value: (root.keyboardInfo.usb && root.keyboardInfo.usb.version) || "Non communiqué" },
                        { label: "Vitesse", value: (root.keyboardInfo.usb && root.keyboardInfo.usb.speed) || "Non communiqué" },
                        { label: "Bus / port", value: (root.keyboardInfo.usb && root.keyboardInfo.usb.bus) || "Non communiqué" },
                        { label: "Interfaces", value: (root.keyboardInfo.usb && root.keyboardInfo.usb.interfaces) || "Non communiqué" }
                    ]
                    delegate: RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        Text {
                            text: modelData.label
                            color: root.muted
                            font.pixelSize: 12
                            Layout.preferredWidth: 130
                        }

                        Text {
                            Layout.fillWidth: true
                            text: modelData.value
                            color: root.text
                            font.pixelSize: 13
                            wrapMode: Text.WordWrap
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    height: 1
                    color: root.border
                }

                Text {
                    text: "Bus MIDI"
                    color: root.text
                    font.pixelSize: 14
                    font.bold: true
                }

                Repeater {
                    model: [
                        { label: "Périphérique MIDI", value: (root.keyboardInfo.midi_bus && root.keyboardInfo.midi_bus.card) || "Non communiqué" },
                        { label: "RawMIDI", value: (root.keyboardInfo.midi_bus && root.keyboardInfo.midi_bus.rawmidi) || "Non communiqué" },
                        { label: "Client / périphérique", value: (root.keyboardInfo.midi_bus && root.keyboardInfo.midi_bus.client) || "Non communiqué" },
                        { label: "Port / capacités", value: (root.keyboardInfo.midi_bus && root.keyboardInfo.midi_bus.port) || "Non communiqué" }
                    ]
                    delegate: RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        Text {
                            text: modelData.label
                            color: root.muted
                            font.pixelSize: 12
                            Layout.preferredWidth: 130
                        }

                        Text {
                            Layout.fillWidth: true
                            text: modelData.value
                            color: root.text
                            font.pixelSize: 13
                            wrapMode: Text.WordWrap
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    height: 1
                    color: root.border
                }

                Text {
                    text: "Fonctions utilisées par l'application"
                    color: root.text
                    font.pixelSize: 14
                    font.bold: true
                }

                Repeater {
                    model: root.keyboardInfo.functions || []
                    delegate: Text {
                        Layout.fillWidth: true
                        text: "• " + modelData
                        color: root.muted
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                    }
                }

                ActionButton {
                    Layout.fillWidth: true
                    text: "Fermer"
                    primary: true
                    onClicked: keyboardInfoPopup.close()
                }
            }
            }
        }
    }

    FileDialog {
        id: soundfontDialog
        title: "Choisir un SoundFont"
        // Android : le sélecteur SAF filtre par type MIME déduit des filtres.
        // Les extensions .sf2/.sf3 n'ont pas de type MIME universel, ce qui
        // grise les fichiers ; on laisse tout sélectionnable (type */*).
        nameFilters: Qt.platform.os === "android" ? [] : ["SoundFonts (*.sf2 *.sf3)", "Tous les fichiers (*)"]
        onAccepted: controller.set_soundfont(selectedFile.toString())
    }
}
