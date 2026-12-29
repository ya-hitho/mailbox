import QtQuick
import QtQuick.Layouts
import Mailbox
import Mailbox.Ui

// Setup step 2 and "Change calendars" (artboard BookAppSetupCalendars): each account with its
// calendars to check (own writable ones on, read-only ones off), and the calendar new bookings
// go into. `choices` are the setup's calendars ({ connectionId, remoteId, name, checkBusy,
// target }); a change emits `edited(choices)`.
ColumnLayout {
    id: root
    objectName: "bookingCalendarsStep"
    property var choices: []
    signal edited(var choices)
    spacing: 0

    readonly property var accounts: BookingKit.core("calendars.accounts", { accounts: BookingKit.accounts, choices: root.choices })
    readonly property var target: BookingKit.core("calendars.target", { choices: choices })

    function setChecked(choice, on) {
        root.edited(BookingKit.core("calendars.setChecked", {
            choices: root.choices, connectionId: choice.connectionId, remoteId: choice.remoteId, on: on
        }))
    }
    function setTarget(key) {
        root.edited(BookingKit.core("calendars.setTarget", { choices: root.choices, key: key }))
    }
    function listed(choice) {
        return BookingKit.core("calendars.listed", { choice: choice, accounts: BookingKit.accounts })
    }
    // "Main calendar", "Read-only".
    function meta(choice) {
        const kind = BookingKit.core("calendars.meta", { choice: choice, accounts: BookingKit.accounts })
        return kind === "readOnly" ? qsTr("Read-only") : kind === "primary" ? qsTr("Main calendar") : ""
    }

    Label {
        style: Theme.text.subtitle
        text: qsTr("Choose the calendars to check")
        Accessible.role: Accessible.Heading
    }
    BalancedLabel {
        Layout.topMargin: 4
        horizontalAlignment: Text.AlignLeft
        maximumWidth: 320
        style: Theme.text.row
        lineHeight: Theme.px(20)
        color: Theme.fgMuted
        text: qsTr("Mailbox never offers a time when one of these calendars is busy.")
    }
    // .bk-cals: accounts and their calendars, 24 px under the lede.
    ColumnLayout {
        Layout.fillWidth: true
        Layout.topMargin: 24
        spacing: 0
        Repeater {
            model: root.accounts
            delegate: ColumnLayout {
                id: accountBlock
                required property var modelData
                required property int index
                Layout.fillWidth: true
                spacing: 0
                // .bk-cals__acct: 32 px, margin-top 8 after the first.
                RowLayout {
                    Layout.fillWidth: true
                    Layout.topMargin: accountBlock.index > 0 ? 8 : 0
                    Layout.minimumHeight: 32
                    spacing: 8
                    AccountMark { tone: accountBlock.modelData.tone }
                    Label { style: Theme.text.label; lineHeight: Theme.px(18); text: accountBlock.modelData.name }
                    Label {
                        Layout.fillWidth: true
                        style: Theme.text.caption
                        color: Theme.fgSubtle
                        elide: Text.ElideRight
                        text: accountBlock.modelData.address
                    }
                    RowLayout {
                        spacing: 5
                        readonly property bool google: accountBlock.modelData.kind === "google"
                        HoverHandler { id: howHover }
                        Tooltip {
                            parent: parent
                            visible: howHover.hovered
                            text: parent.google ? qsTr("Google gives the calendar its own access. It cannot open mail.")
                                : qsTr("This calendar signs in with your account password, which also opens mail. The service encrypts it and uses it only for the calendar.")
                        }
                        Icon { name: parent.google ? "shield" : "lock"; size: 12; color: Theme.fgSubtle }
                        Label { style: Theme.text.caption; color: Theme.fgSubtle; text: parent.google ? qsTr("Calendar access only") : qsTr("Password, encrypted") }
                    }
                }
                Repeater {
                    model: root.choices.filter(c => c.connectionId === String(accountBlock.modelData.id))
                    delegate: CalendarCheck {
                        account: accountBlock.modelData
                    }
                }
            }
        }
    }

    // .bk-calrow: a check in the calendar's color (the kit Checkbox, as the Calendar panel colors
    // it), its name, its kind on the right (32 px).
    component CalendarCheck: ListRow {
        id: row
        required property var modelData
        required property var account
        readonly property var calendar: root.listed(modelData)
        objectName: "bookingCalendarCheck"
        Layout.fillWidth: true
        Layout.leftMargin: -4
        Layout.rightMargin: -4
        onCard: false
        radius: Theme.radiusSm
        chevron: false
        checkable: true
        checked: modelData.checkBusy
        minimumHeight: 32
        gap: 10
        topPadding: 0
        bottomPadding: 0
        leftPadding: 4
        rightPadding: 4
        titleStyle: Theme.text.row
        titleColor: modelData.checkBusy ? Theme.fg : Theme.fgMuted
        text: modelData.name
        onClicked: root.setChecked(modelData, !modelData.checkBusy)
        leading: [Checkbox {
            id: box
            readonly property color bar: BookingKit.barOf(row.account, row.calendar)
            focusPolicy: Qt.NoFocus
            text: row.text
            checked: row.modelData.checkBusy
            onClicked: root.setChecked(row.modelData, !row.modelData.checkBusy)
            background: Rectangle {
                implicitWidth: 14; implicitHeight: 14; radius: Theme.radiusXs
                color: box.checked ? box.bar : "transparent"
                border.width: box.checked ? 0 : 1.5
                border.color: Theme.controlOff
            }
            contentItem: Icon {
                name: "check"; size: 10; stroke: 3
                opacity: box.checked ? 1 : 0
                color: BookingKit.onBarOf(row.account, row.calendar)
            }
        }]
        trailing: [Label { style: Theme.text.caption; color: Theme.fgSubtle; text: root.meta(row.modelData) }]
    }

    // .bk-target: a line, then "Add bookings to".
    Separator { Layout.fillWidth: true; Layout.topMargin: 24 }
    Select {
        id: targetSelect
        objectName: "bookingTarget"
        Layout.fillWidth: true
        Layout.topMargin: 20
        label: qsTr("Add bookings to")
        options: BookingKit.core("calendars.targetOptions", { choices: root.choices, accounts: BookingKit.accounts })
        value: root.target ? root.target.connectionId + "/" + root.target.remoteId : undefined
        placeholder: qsTr("Choose a calendar")
        hint: root.targetHint()
        onActivated: v => root.setTarget(v)
    }
    // "Gmail adds a Meet link and sends the invitation."
    function targetHint() {
        const hint = BookingKit.core("calendars.targetHint", { choices: root.choices, accounts: BookingKit.accounts })
        if (hint.kind === "none") return qsTr("New bookings wait until you choose a calendar for them.")
        return hint.kind === "google" ? qsTr("%1 adds a Meet link and sends the invitation.").arg(hint.name)
            : qsTr("%1 sends the invitation.").arg(hint.name)
    }
}
