import QtQuick
import QtQuick.Layouts
import Mailbox
import Mailbox.Ui

// A host action on a booking, in the card that shows it (artboards BookAppCardMove,
// BookAppCardAsk, BookAppCardCancel): "move" picks a new time in the card (the host's limits do
// not apply), "ask" sends the invitee a link to pick one, "cancel" removes it from both
// calendars. A message to the invitee is optional. `finished(text)` says what happened.
ColumnLayout {
    id: root
    required property var booking
    // "move", "ask" or "cancel".
    required property string mode
    signal closed()
    signal finished(string text)
    signal failed(string text)
    spacing: 8

    readonly property string first: BookingKit.core("action.first", { name: booking?.name ?? "" })
    readonly property var eventType: BookingKit.eventType(booking?.eventTypeId)
    readonly property int length: BookingKit.core("action.length", { start: booking?.start ?? "", end: booking?.end ?? "" })

    BookingCall {
        id: act
        onDone: () => root.finished(root.mode === "cancel" ? qsTr("Booking canceled. %1 gets an email.").arg(root.first)
            : root.mode === "move" ? qsTr("Booking moved. %1 gets an email with the new time.").arg(root.first)
            : qsTr("Request sent. The booking stays until %1 picks a new time.").arg(root.first))
        onFailed: text => root.failed(text)
    }
    function confirm() {
        const plan = BookingKit.core("action.confirmPlan", {
            mode: mode, id: booking?.id ?? "", picked: picked, message: message.text, busy: act.busy
        })
        if (plan.run) act.run(plan.op, plan.args)
    }
    KeyAction { action: "booking.confirm"; enabled: root.visible && root.mode === "cancel"; onActivated: root.confirm() }
    Component.onCompleted: {
        load()
        Qt.callLater(() => (root.mode === "move" ? root : message.input).forceActiveFocus())
    }

    // Move: three days of free times, from the booking's day on.
    property date from: BookingKit.today
    property var days: []
    property string picked: ""
    function load() {
        if (mode !== "move" || !eventType) return
        const fromIso = Qt.formatDate(from, "yyyy-MM-dd")
        const toIso = BookingKit.core("date.addDays", { date: fromIso, days: 6 })
        slots.run("slots", { eventType: eventType.id, from: fromIso, to: toIso, timezone: Booking.zone, duration: root.length })
    }
    function shiftFrom(days) {
        const iso = Qt.formatDate(from, "yyyy-MM-dd")
        const shifted = BookingKit.core("date.addDays", { date: iso, days: days })
        from = new Date(shifted + "T12:00:00")
    }
    onFromChanged: load()
    BookingCall {
        id: slots
        onDone: answer => { root.days = BookingKit.core("action.moveDays", { answer: answer, bookingStart: root.booking?.start ?? "" }) }
    }
    Component.onDestruction: slots.cancel()

    RowLayout {
        Layout.fillWidth: true
        Label {
            Layout.fillWidth: true
            style: Theme.text.heading
            font.pixelSize: Theme.px(13)
            text: root.mode === "move" ? qsTr("Move this booking")
                : root.mode === "ask" ? qsTr("Ask %1 to pick a new time?").arg(root.first)
                : qsTr("Cancel this booking?")
        }
        IconButton {
            visible: root.mode === "move"
            size: "sm"; icon.name: "chevron-left"; text: qsTr("Earlier days")
            enabled: root.from > BookingKit.today
            onClicked: root.shiftFrom(-7)
        }
        IconButton {
            visible: root.mode === "move"
            size: "sm"; icon.name: "chevron-right"; text: qsTr("Later days")
            onClicked: root.shiftFrom(7)
        }
    }
    BalancedLabel {
        Layout.topMargin: -6
        horizontalAlignment: Text.AlignLeft
        maximumWidth: 250
        style: Theme.text.caption
        color: Theme.fgMuted
        text: root.mode === "move" ? qsTr("Pick a new time. %1 gets an email with it. Your limits do not apply here.").arg(root.first)
            : root.mode === "ask" ? qsTr("%1 gets an email with a link to your free times. The booking stays until %1 picks.").arg(root.first)
            : qsTr("%1 gets an email, and the meeting leaves both calendars.").arg(root.first)
    }
    // .bc__days: three days of three times.
    RowLayout {
        visible: root.mode === "move"
        Layout.fillWidth: true
        Layout.topMargin: 2
        spacing: 6
        Repeater {
            model: root.days
            delegate: ColumnLayout {
                id: day
                required property var modelData
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                Layout.alignment: Qt.AlignTop
                spacing: 4
                Label {
                    Layout.alignment: Qt.AlignHCenter
                    Layout.bottomMargin: 2
                    style: Theme.text.labelSm
                    color: Theme.fgMuted
                    text: Format.locale.toString(new Date(day.modelData.date + "T12:00:00"), "ddd, MMM d")
                }
                Repeater {
                    model: day.modelData.slots
                    delegate: Button {
                        id: slot
                        required property var modelData
                        objectName: "bookingMoveSlot"
                        Layout.fillWidth: true
                        implicitHeight: 28
                        size: "sm"
                        variant: "tonal"
                        checked: root.picked === modelData.start
                        text: BookingKit.time(modelData.start)
                        Accessible.role: Accessible.CheckBox
                        Accessible.checked: checked
                        onClicked: root.picked = checked ? "" : modelData.start
                    }
                }
            }
        }
    }
    BookingTextArea {
        id: message
        objectName: "bookingActionMessage"
        visible: root.mode !== "move"
        Layout.fillWidth: true
        hideLabel: true
        label: qsTr("Message to %1").arg(root.first)
        placeholderText: qsTr("Message to %1 (optional)").arg(root.first)
        minLines: 2
        maxLines: 4
    }
    RowLayout {
        Layout.alignment: Qt.AlignRight
        Layout.topMargin: 4
        spacing: 6
        Button { objectName: "bookingKeepIt"; variant: "ghost"; size: "sm"; text: qsTr("Keep it"); onClicked: root.closed() }
        Button {
            objectName: "bookingConfirmAction"
            size: "sm"
            variant: root.mode === "cancel" ? "danger" : "primary"
            kbd: root.mode === "cancel" ? Keymap.hint("booking.confirm") : ""
            icon.name: root.mode === "ask" ? "send" : ""
            enabled: root.mode !== "move" || root.picked !== ""
            loading: act.busy
            loadingLabel: text
            text: root.mode === "cancel" ? qsTr("Cancel booking")
                : root.mode === "ask" ? qsTr("Send request")
                : root.picked ? qsTr("Move to %1 · %2").arg(Format.locale.toString(new Date(root.picked), "ddd, MMM d")).arg(BookingKit.time(root.picked))
                : qsTr("Move")
            onClicked: root.confirm()
        }
    }
}
