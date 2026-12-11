import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Dialogs
import com.synthalarm 1.0

ApplicationWindow {
    id: root

    width: 420
    height: 880
    minimumWidth: 360
    minimumHeight: 600
    visible: true
    title: "qfluidsynth-mobile"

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

    property int tab: 0
    property var alarms: {
        try {
            var parsed = JSON.parse(controller.alarms_json)
            return parsed instanceof Array ? parsed : []
        } catch (error) {
            return []
        }
    }
    property var instruments: []

    readonly property var instrumentNames: instruments.map(function (item) {
        return item.name
    })

    function pad(number) {
        return number < 10 ? "0" + number : "" + number
    }

    function indexOfProgram(program) {
        for (var i = 0; i < instruments.length; ++i) {
            if (instruments[i].program === program)
                return i
        }
        return 0
    }

    function daySummary(days) {
        if (days === 0)
            return "Une seule fois"
        if (days === 127)
            return "Tous les jours"
        if (days === 31)
            return "Du lundi au vendredi"
        if (days === 96)
            return "Le week-end"
        var names = ["lun", "mar", "mer", "jeu", "ven", "sam", "dim"]
        var parts = []
        for (var i = 0; i < 7; ++i) {
            if (days & (1 << i))
                parts.push(names[i])
        }
        return parts.join(" · ")
    }

    function openEditor(alarm) {
        if (alarm) {
            editor.editingId = alarm.id
            editor.editHour = alarm.hour
            editor.editMinute = alarm.minute
            editor.editDays = alarm.days
            editor.editEnabled = alarm.enabled
            editor.editLabel = alarm.label
            editor.editProgram = alarm.program
            editor.editorTitle = "Modifier l'alarme"
        } else {
            var now = new Date()
            editor.editingId = 0
            editor.editHour = (now.getHours() + 1) % 24
            editor.editMinute = 0
            editor.editDays = 0
            editor.editEnabled = true
            editor.editLabel = "Réveil"
            editor.editProgram = controller.program
            editor.editorTitle = "Nouvelle alarme"
        }
        labelField.text = editor.editLabel
        instrumentEditor.currentIndex = indexOfProgram(editor.editProgram)
        hourTumbler.currentIndex = editor.editHour
        minuteTumbler.currentIndex = editor.editMinute
        editor.open()
    }

    function saveEditor() {
        var program = editor.editProgram
        if (instruments.length > 0)
            program = instruments[Math.max(0, instrumentEditor.currentIndex)].program
        controller.save_alarm(hourTumbler.currentIndex,
                             minuteTumbler.currentIndex,
                             editor.editDays,
                             editor.editingId > 0 ? editor.editEnabled : true,
                             labelField.text,
                             program,
                             editor.editingId)
        editor.close()
    }

    AlarmController {
        id: controller
    }

    Component.onCompleted: {
        try {
            instruments = JSON.parse(controller.instruments_json)
        } catch (error) {
            instruments = []
        }
        controller.start_scheduler()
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

    component Toggle: Item {
        id: toggle

        property bool checked: false
        signal toggled()

        implicitWidth: 52
        implicitHeight: 30

        Rectangle {
            anchors.fill: parent
            radius: height / 2
            color: toggle.checked ? root.accent : root.surfaceAlt
            border.width: toggle.checked ? 0 : 1
            border.color: root.border

            Behavior on color {
                ColorAnimation { duration: 120 }
            }
        }

        Rectangle {
            width: 22
            height: 22
            radius: 11
            y: 4
            x: toggle.checked ? toggle.width - width - 4 : 4
            color: toggle.checked ? root.accentText : root.muted

            Behavior on x {
                NumberAnimation { duration: 120 }
            }
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: toggle.toggled()
        }
    }

    component InstrumentCombo: ComboBox {
        id: combo

        model: root.instrumentNames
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

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // ── En-tête ─────────────────────────────────────────────────────
        Item {
            Layout.fillWidth: true
            Layout.preferredHeight: 92
            Layout.topMargin: 8

            Column {
                anchors.left: parent.left
                anchors.leftMargin: 22
                anchors.verticalCenter: parent.verticalCenter
                spacing: 3

                Text {
                    text: "Réveil"
                    color: root.text
                    font.pixelSize: 30
                    font.bold: true
                }

                Text {
                    text: "FluidSynth · " + (controller.soundfont_ok ? "SoundFont prêt" : "SoundFont à choisir")
                    color: controller.soundfont_ok ? root.muted : root.warning
                    font.pixelSize: 13
                }
            }

            Rectangle {
                visible: root.tab === 0
                width: 52
                height: 52
                radius: 26
                anchors.right: parent.right
                anchors.rightMargin: 20
                anchors.verticalCenter: parent.verticalCenter
                color: root.accent

                Text {
                    anchors.centerIn: parent
                    text: "+"
                    color: root.accentText
                    font.pixelSize: 32
                    font.bold: true
                    y: -2
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.openEditor(null)
                }
            }
        }

        // ── Pages ───────────────────────────────────────────────────────
        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: root.tab

            // Alarmes
            Item {
                ListView {
                    id: alarmList
                    anchors.fill: parent
                    anchors.leftMargin: 16
                    anchors.rightMargin: 16
                    anchors.topMargin: 4
                    anchors.bottomMargin: 12
                    clip: true
                    spacing: 12
                    model: root.alarms
                    boundsBehavior: Flickable.StopAtBounds

                    delegate: Rectangle {
                        id: alarmCard

                        required property var modelData

                        width: alarmList.width
                        height: 104
                        radius: 20
                        color: root.surface
                        border.width: 1
                        border.color: root.border

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.openEditor(alarmCard.modelData)
                        }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 18
                            anchors.rightMargin: 16
                            spacing: 12

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 1

                                Text {
                                    text: root.pad(alarmCard.modelData.hour) + ":" + root.pad(alarmCard.modelData.minute)
                                    color: alarmCard.modelData.enabled ? root.text : root.muted
                                    font.pixelSize: 36
                                    font.bold: true
                                }

                                Text {
                                    text: alarmCard.modelData.label
                                    color: alarmCard.modelData.enabled ? root.text : root.muted
                                    font.pixelSize: 14
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }

                                Text {
                                    text: root.daySummary(alarmCard.modelData.days)
                                    color: root.muted
                                    font.pixelSize: 12
                                }
                            }

                            Toggle {
                                checked: alarmCard.modelData.enabled
                                onToggled: controller.set_alarm_enabled(alarmCard.modelData.id, !alarmCard.modelData.enabled)
                            }
                        }
                    }
                }

                Column {
                    visible: root.alarms.length === 0
                    anchors.centerIn: parent
                    width: parent.width - 72
                    spacing: 12

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: "⏰"
                        font.pixelSize: 52
                        color: root.muted
                    }

                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: "Aucune alarme"
                        color: root.text
                        font.pixelSize: 20
                        font.bold: true
                    }

                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: "Choisissez une heure et un instrument du SoundFont : FluidSynth jouera la sonnerie."
                        color: root.muted
                        font.pixelSize: 13
                        wrapMode: Text.WordWrap
                    }

                    Item {
                        width: 1
                        height: 6
                    }

                    ActionButton {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: "Créer une alarme"
                        primary: true
                        onClicked: root.openEditor(null)
                    }
                }
            }

            // Réglages
            Flickable {
                contentWidth: width
                contentHeight: settingsColumn.implicitHeight + 40
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                ColumnLayout {
                    id: settingsColumn
                    x: 16
                    y: 4
                    width: parent.width - 32
                    spacing: 12

                    // SoundFont
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: soundfontColumn.implicitHeight + 32
                        radius: 20
                        color: root.surface
                        border.width: 1
                        border.color: root.border

                        ColumnLayout {
                            id: soundfontColumn
                            anchors.fill: parent
                            anchors.margins: 16
                            spacing: 10

                            Text {
                                text: "SoundFont"
                                color: root.text
                                font.pixelSize: 16
                                font.bold: true
                            }

                            Text {
                                Layout.fillWidth: true
                                text: "Fichier .sf2 ou .sf3 qui fournit les instruments joués par FluidSynth."
                                color: root.muted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }

                            TextField {
                                id: soundfontField
                                Layout.fillWidth: true
                                text: controller.soundfont_path
                                color: root.text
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
                                    border.color: soundfontField.activeFocus ? root.accent : root.border
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10

                                ActionButton {
                                    text: "Parcourir…"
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
                        }
                    }

                    // Synthé MIDI
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: synthColumn.implicitHeight + 32
                        radius: 20
                        color: root.surface
                        border.width: 1
                        border.color: root.border

                        ColumnLayout {
                            id: synthColumn
                            anchors.fill: parent
                            anchors.margins: 16
                            spacing: 10

                            Text {
                                text: "Synthé MIDI (clavier USB)"
                                color: root.text
                                font.pixelSize: 16
                                font.bold: true
                            }

                            Text {
                                Layout.fillWidth: true
                                text: "Sortie audio, entrée MIDI, SoundFonts et gain."
                                color: root.muted
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }

                            ActionButton {
                                text: "Rafraîchir les périphériques"
                                compact: true
                                onClicked: controller.refresh_devices()
                            }

                            Text { text: "Sortie audio"; color: root.muted; font.pixelSize: 12 }
                            ComboBox {
                                id: outputCombo
                                Layout.fillWidth: true
                                model: JSON.parse(controller.output_devices_json || "[]")
                                currentIndex: {
                                    var m = JSON.parse(controller.output_devices_json || "[]");
                                    var i = m.indexOf(controller.output_device);
                                    return i >= 0 ? i : 0;
                                }
                                onActivated: controller.apply_output_device(currentText)
                            }

                            Text { text: "Entrée MIDI"; color: root.muted; font.pixelSize: 12 }
                            ComboBox {
                                id: midiCombo
                                Layout.fillWidth: true
                                textRole: "label"
                                valueRole: "id"
                                model: JSON.parse(controller.midi_inputs_json || "[]")
                                onActivated: controller.apply_midi_input(currentValue)
                            }

                            Text { text: "SoundFont actif"; color: root.muted; font.pixelSize: 12 }
                            ComboBox {
                                id: sfCombo
                                Layout.fillWidth: true
                                model: JSON.parse(controller.soundfonts_json || "[]")
                                currentIndex: controller.active_soundfont
                                onActivated: controller.apply_active_soundfont(index)
                            }

                            ActionButton {
                                text: "Ajouter un SoundFont"
                                compact: true
                                onClicked: soundfontDialog.open()
                            }

                            Text { text: "Gain"; color: root.muted; font.pixelSize: 12 }
                            Slider {
                                Layout.fillWidth: true
                                from: 0.0
                                to: 2.0
                                value: controller.gain
                                onMoved: controller.apply_gain_value(value)
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                Text { text: "Local control"; color: root.text; font.pixelSize: 13 }
                                Item { Layout.fillWidth: true }
                                Switch {
                                    checked: controller.local_control
                                    onToggled: controller.apply_local_control(checked)
                                }
                            }
                        }
                    }

                    // Sonnerie
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: soundColumn.implicitHeight + 32
                        radius: 20
                        color: root.surface
                        border.width: 1
                        border.color: root.border

                        ColumnLayout {
                            id: soundColumn
                            anchors.fill: parent
                            anchors.margins: 16
                            spacing: 12

                            Text {
                                text: "Sonnerie"
                                color: root.text
                                font.pixelSize: 16
                                font.bold: true
                            }

                            Text {
                                text: "Instrument General MIDI"
                                color: root.muted
                                font.pixelSize: 12
                            }

                            InstrumentCombo {
                                id: settingsInstrument
                                Layout.fillWidth: true
                                currentIndex: root.indexOfProgram(controller.program)
                                onActivated: function (index) {
                                    if (index >= 0 && index < root.instruments.length)
                                        controller.choose_program(root.instruments[index].program)
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 12

                                Text {
                                    text: "Volume"
                                    color: root.muted
                                    font.pixelSize: 12
                                }

                                Slider {
                                    id: volumeSlider
                                    Layout.fillWidth: true
                                    from: 0
                                    to: 1
                                    value: controller.volume
                                    onMoved: controller.apply_volume(value)

                                    background: Rectangle {
                                        x: volumeSlider.leftPadding
                                        y: volumeSlider.topPadding + volumeSlider.availableHeight / 2 - height / 2
                                        width: volumeSlider.availableWidth
                                        height: 6
                                        radius: 3
                                        color: root.border

                                        Rectangle {
                                            width: volumeSlider.visualPosition * parent.width
                                            height: parent.height
                                            radius: 3
                                            color: root.accent
                                        }
                                    }

                                    handle: Rectangle {
                                        x: volumeSlider.leftPadding + volumeSlider.visualPosition * (volumeSlider.availableWidth - width)
                                        y: volumeSlider.topPadding + volumeSlider.availableHeight / 2 - height / 2
                                        width: 22
                                        height: 22
                                        radius: 11
                                        color: root.text
                                        border.width: 4
                                        border.color: root.accent
                                    }

                                    Connections {
                                        target: controller
                                        function onVolumeChanged() {
                                            if (!volumeSlider.pressed)
                                                volumeSlider.value = controller.volume
                                        }
                                    }
                                }

                                Text {
                                    text: Math.round(volumeSlider.value * 100) + " %"
                                    color: root.text
                                    font.pixelSize: 12
                                    horizontalAlignment: Text.AlignRight
                                    Layout.preferredWidth: 40
                                }
                            }

                            ActionButton {
                                Layout.fillWidth: true
                                text: "Tester la sonnerie"
                                onClicked: controller.preview_sound()
                            }
                        }
                    }

                    // Snooze
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: snoozeRow.implicitHeight + 32
                        radius: 20
                        color: root.surface
                        border.width: 1
                        border.color: root.border

                        RowLayout {
                            id: snoozeRow
                            anchors.fill: parent
                            anchors.margins: 16
                            spacing: 12

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 2

                                Text {
                                    text: "Snooze"
                                    color: root.text
                                    font.pixelSize: 16
                                    font.bold: true
                                }

                                Text {
                                    text: "Délai avant la prochaine sonnerie"
                                    color: root.muted
                                    font.pixelSize: 12
                                }
                            }

                            ActionButton {
                                text: "−"
                                compact: true
                                implicitWidth: 40
                                enabled: controller.snooze_minutes > 1
                                onClicked: controller.apply_snooze_minutes(controller.snooze_minutes - 1)
                            }

                            Text {
                                text: controller.snooze_minutes + " min"
                                color: root.text
                                font.pixelSize: 14
                                font.bold: true
                                Layout.preferredWidth: 52
                                horizontalAlignment: Text.AlignHCenter
                            }

                            ActionButton {
                                text: "+"
                                compact: true
                                implicitWidth: 40
                                enabled: controller.snooze_minutes < 30
                                onClicked: controller.apply_snooze_minutes(controller.snooze_minutes + 1)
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
                        text: "synth-alarm 0.1 · FluidSynth + CPAL"
                        color: root.border
                        font.pixelSize: 11
                        horizontalAlignment: Text.AlignHCenter
                    }
                }
            }
        }

        // ── Barre d'onglets ─────────────────────────────────────────────
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 68
            color: root.surface

            Rectangle {
                anchors.top: parent.top
                width: parent.width
                height: 1
                color: root.border
            }

            RowLayout {
                anchors.fill: parent
                spacing: 0

                Item {
                    Layout.fillWidth: true
                    Layout.fillHeight: true

                    Column {
                        anchors.centerIn: parent
                        spacing: 3

                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: "⏰"
                            font.pixelSize: 19
                            opacity: root.tab === 0 ? 1 : 0.45
                        }

                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: "Alarmes"
                            color: root.tab === 0 ? root.accent : root.muted
                            font.pixelSize: 12
                            font.bold: root.tab === 0
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.tab = 0
                    }
                }

                Item {
                    Layout.fillWidth: true
                    Layout.fillHeight: true

                    Column {
                        anchors.centerIn: parent
                        spacing: 3

                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: "⚙"
                            font.pixelSize: 19
                            opacity: root.tab === 1 ? 1 : 0.45
                            color: root.tab === 1 ? root.accent : root.text
                        }

                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: "Réglages"
                            color: root.tab === 1 ? root.accent : root.muted
                            font.pixelSize: 12
                            font.bold: root.tab === 1
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.tab = 1
                    }
                }
            }
        }
    }

    // ── Éditeur d'alarme ────────────────────────────────────────────────
    Dialog {
        id: editor

        property int editingId: 0
        property int editHour: 7
        property int editMinute: 0
        property int editDays: 0
        property bool editEnabled: true
        property string editLabel: "Réveil"
        property int editProgram: 11
        property string editorTitle: "Nouvelle alarme"

        parent: Overlay.overlay
        anchors.centerIn: parent
        width: Math.min(root.width - 24, 420)
        modal: true
        padding: 20
        closePolicy: Popup.CloseOnEscape

        background: Rectangle {
            color: root.surface
            radius: 24
            border.width: 1
            border.color: root.border
        }

        contentItem: ColumnLayout {
            spacing: 14

            Text {
                text: editor.editorTitle
                color: root.text
                font.pixelSize: 20
                font.bold: true
            }

            RowLayout {
                Layout.alignment: Qt.AlignHCenter
                spacing: 8

                Tumbler {
                    id: hourTumbler
                    Layout.preferredWidth: 72
                    Layout.preferredHeight: 148
                    model: 24
                    visibleItemCount: 3
                    wrap: true

                    delegate: Text {
                        required property int index
                        required property int modelData
                        text: root.pad(modelData)
                        color: root.text
                        font.pixelSize: 34
                        font.bold: true
                        opacity: 0.22 + 0.78 * Math.max(0, 1 - Math.abs(Tumbler.displacement))
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                }

                Text {
                    text: ":"
                    color: root.muted
                    font.pixelSize: 34
                    font.bold: true
                    Layout.alignment: Qt.AlignVCenter
                }

                Tumbler {
                    id: minuteTumbler
                    Layout.preferredWidth: 72
                    Layout.preferredHeight: 148
                    model: 60
                    visibleItemCount: 3
                    wrap: true

                    delegate: Text {
                        required property int index
                        required property int modelData
                        text: root.pad(modelData)
                        color: root.text
                        font.pixelSize: 34
                        font.bold: true
                        opacity: 0.22 + 0.78 * Math.max(0, 1 - Math.abs(Tumbler.displacement))
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                }
            }

            Text {
                text: "Jours"
                color: root.muted
                font.pixelSize: 12
            }

            Row {
                Layout.alignment: Qt.AlignHCenter
                spacing: 5

                Repeater {
                    model: 7

                    Rectangle {
                        width: 38
                        height: 38
                        radius: 19
                        color: (editor.editDays & (1 << index)) ? root.accent : root.field
                        border.width: 1
                        border.color: (editor.editDays & (1 << index)) ? root.accent : root.border

                        Text {
                            anchors.centerIn: parent
                            text: ["L", "M", "M", "J", "V", "S", "D"][index]
                            color: (editor.editDays & (1 << index)) ? root.accentText : root.text
                            font.pixelSize: 13
                            font.bold: true
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: editor.editDays ^= (1 << index)
                        }
                    }
                }
            }

            Text {
                text: editor.editDays === 0
                      ? "Alarme unique : elle se désactivera après avoir sonné."
                      : root.daySummary(editor.editDays)
                color: root.muted
                font.pixelSize: 12
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
            }

            TextField {
                id: labelField
                Layout.fillWidth: true
                placeholderText: "Nom de l'alarme"
                color: root.text
                placeholderTextColor: root.muted
                font.pixelSize: 14
                selectByMouse: true
                leftPadding: 12
                rightPadding: 12
                background: Rectangle {
                    implicitHeight: 44
                    radius: 12
                    color: root.field
                    border.width: 1
                    border.color: labelField.activeFocus ? root.accent : root.border
                }
            }

            InstrumentCombo {
                id: instrumentEditor
                Layout.fillWidth: true
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10

                ActionButton {
                    visible: editor.editingId > 0
                    text: "Supprimer"
                    danger: true
                    compact: true
                    onClicked: {
                        controller.delete_alarm(editor.editingId)
                        editor.close()
                    }
                }

                Item {
                    Layout.fillWidth: true
                }

                ActionButton {
                    text: "Annuler"
                    compact: true
                    onClicked: editor.close()
                }

                ActionButton {
                    text: "Enregistrer"
                    primary: true
                    compact: true
                    onClicked: root.saveEditor()
                }
            }
        }
    }

    FileDialog {
        id: soundfontDialog
        title: "Choisir un SoundFont"
        nameFilters: ["SoundFonts (*.sf2 *.sf3)", "Tous les fichiers (*)"]
        onAccepted: controller.set_soundfont(selectedFile.toString())
    }

    // ── Écran de sonnerie ───────────────────────────────────────────────
    Rectangle {
        id: ringingOverlay

        anchors.fill: parent
        z: 100
        visible: controller.ringing
        gradient: Gradient {
            GradientStop { position: 0.0; color: "#2a0a16" }
            GradientStop { position: 1.0; color: "#0b0e14" }
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 28
            spacing: 10

            Item { Layout.fillHeight: true }

            Text {
                Layout.fillWidth: true
                text: "A L A R M E"
                color: root.danger
                font.pixelSize: 14
                font.bold: true
                font.letterSpacing: 5
                horizontalAlignment: Text.AlignHCenter
            }

            Item {
                Layout.preferredWidth: 300
                Layout.preferredHeight: 300
                Layout.alignment: Qt.AlignHCenter

                Rectangle {
                    id: pulse

                    width: 260
                    height: 260
                    radius: 130
                    anchors.centerIn: parent
                    color: "transparent"
                    border.width: 2
                    border.color: root.danger

                    SequentialAnimation {
                        running: controller.ringing
                        loops: Animation.Infinite

                        ParallelAnimation {
                            NumberAnimation {
                                target: pulse
                                property: "scale"
                                from: 0.75
                                to: 1.45
                                duration: 1500
                                easing.type: Easing.OutQuad
                            }
                            NumberAnimation {
                                target: pulse
                                property: "opacity"
                                from: 0.5
                                to: 0.0
                                duration: 1500
                                easing.type: Easing.OutQuad
                            }
                        }

                        PropertyAction {
                            target: pulse
                            property: "scale"
                            value: 0.75
                        }
                    }
                }

                ColumnLayout {
                    anchors.centerIn: parent
                    spacing: 4

                    Text {
                        Layout.fillWidth: true
                        text: controller.ringing_time
                        color: root.text
                        font.pixelSize: 68
                        font.bold: true
                        horizontalAlignment: Text.AlignHCenter
                    }

                    Text {
                        Layout.fillWidth: true
                        text: controller.ringing_label
                        color: root.muted
                        font.pixelSize: 18
                        horizontalAlignment: Text.AlignHCenter
                        elide: Text.ElideRight
                    }
                }
            }

            Text {
                Layout.fillWidth: true
                text: "Sonnerie synthétisée par FluidSynth"
                color: root.muted
                font.pixelSize: 12
                horizontalAlignment: Text.AlignHCenter
            }

            Item { Layout.fillHeight: true }

            ActionButton {
                Layout.fillWidth: true
                text: "Snooze " + controller.snooze_minutes + " min"
                onClicked: controller.snooze()
            }

            ActionButton {
                Layout.fillWidth: true
                text: "Arrêter"
                danger: true
                onClicked: controller.stop_alarm()
            }
        }
    }
}
