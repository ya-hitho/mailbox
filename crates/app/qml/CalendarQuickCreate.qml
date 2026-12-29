import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Templates as T
import QtQuick.Layouts
import Mailbox
import Mailbox.Ui

// EventCreate, quick mode. The draft block in the grid is this popup's anchor.
CalendarQuickCard {
    id: card
    objectName: "calendarQuickCreate"
    CalendarEditorsCore { id: editorCore }
    bodyHeight: column.implicitHeight
    blockDismissal: saving || repeatForm.pickerVisible || startButton.open || endButton.open
        || (picker.item?.visible ?? false)
    readonly property var datePicker: picker.item
    required property var choices
    required property date day
    required property int firstMinute
    required property int lastMinute
    required property string calendarKey
    required property var formatClock
    property string requestId
    property string errorText
    property bool saving: false
    property bool waitingForGoogle: false
    property bool uncertain: false
    readonly property bool editing: !saving && !uncertain
    property bool addMeet: false
    // An all-day event covers the whole day: it has no times, and the provider keeps it as a date.
    property bool allDay: false
    // An all-day event's days after `day`, so a new start keeps the length.
    property int extraDays: 0
    readonly property date lastDay: dayAfter(extraDays)
    signal dayEdited(date value)
    readonly property var guests: guestField.guests
    signal cancelConsentRequested()
    property alias title: titleInput.text
    signal saveRequested(string calendar, string title, double start, double end, string requestId, string guestsJson, bool addMeet, string recurrenceJson)
    // `endDate` is the day after the event's last day (YYYY-MM-DD), as iCalendar's DTEND is.
    signal saveAllDayRequested(string calendar, string title, string startDate, string endDate, string requestId, string guestsJson, bool addMeet, string recurrenceJson)
    signal timeEdited(int first, int last)
    signal dismissed()
    // The draft's times in minutes after midnight; 1440 ends at midnight.
    property int startMinute: firstMinute
    property int endMinute: lastMinute
    readonly property date start: atMinute(startMinute)
    readonly property date end: atMinute(endMinute)
    readonly property var derived: {
        const startDate = atMinute(startMinute)
        const endDate = atMinute(endMinute)
        const startMs = startDate.getTime(), endMs = endDate.getTime()
        return JSON.parse(editorCore.quickCreateDerived(JSON.stringify({
            allDay, extraDays, startMinute, endMinute, saving, title,
            calendarKnown: choices.some(c => c.value === calendarKey),
            repeatError: repeatForm.error !== "",
            clockStartOk: startDate.getHours() * 60 + startDate.getMinutes() === startMinute,
            clockEndOk: endMinute === 1440 || endDate.getHours() * 60 + endDate.getMinutes() === endMinute,
            startBeforeEnd: startDate < endDate,
            startMs: isNaN(startMs) ? null : startMs,
            endMs: isNaN(endMs) ? null : endMs
        })))
    }
    readonly property bool validRange: derived.validRange
    readonly property string validationText: errorText || repeatForm.error || guestField.error
        || (validRange ? "" : derived.rangeErrorKind === "endDate"
            ? qsTr("Choose an end date on or after the start date.")
            : qsTr("Choose an end time after the start."))
    readonly property bool canSave: derived.canSave
    readonly property int durationMinutes: derived.durationMinutes

    function atMinute(value) {
        return new Date(day.getFullYear(), day.getMonth(), day.getDate(), 0, value)
    }
    // Noon, so a clock change never moves the day.
    function dayAfter(count) {
        const p = JSON.parse(editorCore.quickCreateDayAfter(day.getFullYear(), day.getMonth() + 1, day.getDate(), count))
        return new Date(p.year, p.month - 1, p.day, 12)
    }
    function daysTo(value) {
        return editorCore.quickCreateDaysTo(day.getFullYear(), day.getMonth() + 1, day.getDate(),
            value.getFullYear(), value.getMonth() + 1, value.getDate())
    }
    function chooseDay(button, pickingStart) {
        picker.active = true
        picker.item.anchor = button
        picker.item.pickingStart = pickingStart
        picker.item.openAt(pickingStart ? dayAfter(0) : lastDay)
    }
    function draftFields() {
        return JSON.parse(editorCore.quickCreateDraftFields(JSON.stringify({
            title, calendarKey, requestId, guestText: guestField.text, guestList: guestField.guests,
            addMeet, allDay, extraDays, uncertain: uncertain || saving, errorText,
            repeat: { preset: repeatForm.preset, frequency: repeatForm.frequency, weekdays: repeatForm.weekdays,
                autoDay: repeatForm.autoDay, ending: repeatForm.ending, monthly: repeatForm.monthly,
                until: Qt.formatDate(repeatForm.until,"yyyy-MM-dd"), untilPicked: repeatForm.untilPicked,
                interval: repeatForm.intervalText, count: repeatForm.countText }
        })))
    }
    function restoreFields(fields) {
        const p = JSON.parse(editorCore.quickCreateRestoreFields(JSON.stringify(fields ?? {}), firstMinute, lastMinute))
        title = p.title; calendarKey = p.calendarKey; requestId = p.requestId
        // The draft's own `first` and `last` came back as firstMinute and lastMinute.
        startMinute = p.startMinute; endMinute = p.endMinute
        guestField.reset(p.guestList); guestField.text = p.guestText; guestField.adding = p.adding
        addMeet = p.addMeet; allDay = p.allDay; extraDays = p.extraDays; uncertain = p.uncertain; errorText = p.errorText
        const repeat = p.repeat
        repeatForm.preset = repeat.preset; repeatForm.frequency = repeat.frequency; repeatForm.weekdays = repeat.weekdays
        repeatForm.autoDay = repeat.autoDay
        repeatForm.ending = repeat.ending; repeatForm.monthly = repeat.monthly
        repeatForm.intervalText = repeat.intervalText; repeatForm.countText = repeat.countText
        repeatForm.until = new Date(repeat.until+"T12:00:00")
        repeatForm.untilPicked = repeat.untilPicked
        place(); open()
    }
    function begin(key, id) {
        const p = JSON.parse(editorCore.quickCreateBegin(key ?? "", id ?? "", firstMinute, lastMinute))
        calendarKey = p.calendarKey
        requestId = p.requestId
        title = p.title
        guestField.reset(p.guests)
        addMeet = p.addMeet
        allDay = p.allDay
        extraDays = p.extraDays
        repeatForm.reset()
        uncertain = p.uncertain
        waitingForGoogle = p.waitingForGoogle
        startMinute = p.startMinute
        endMinute = p.endMinute
        errorText = p.errorText
        saving = p.saving
        place()
        open()
    }
    function submit() {
        if (!canSave) return
        if (!guestField.commit()) { guestField.open(); return }
        const plan = JSON.parse(editorCore.quickCreateSubmitPlan(JSON.stringify({
            canSave, title, calendarKey, requestId, guests: guestField.emails, addMeet, allDay, extraDays,
            day: { year: day.getFullYear(), month: day.getMonth() + 1, day: day.getDate() },
            startMs: start.getTime(), endMs: end.getTime(),
            rule: repeatForm.rule ? JSON.stringify(repeatForm.rule) : ""
        })))
        if (plan.action === "none") return
        saving = plan.saving
        errorText = plan.errorText
        if (plan.action === "allDay") {
            saveAllDayRequested(plan.calendar, plan.title, plan.startDate, plan.endDate,
                plan.requestId, plan.guestsJson, plan.addMeet, plan.recurrenceJson)
        } else if (plan.action === "timed") {
            saveRequested(plan.calendar, plan.title, plan.startMs, plan.endMs,
                plan.requestId, plan.guestsJson, plan.addMeet, plan.recurrenceJson)
        }
    }
    function finish(id, error, uncertainOutcome) {
        const plan = JSON.parse(editorCore.quickCreateFinishPlan(requestId, id ?? "", error ?? "", !!uncertainOutcome))
        if (!plan.matches) return
        saving = plan.saving
        waitingForGoogle = plan.waitingForGoogle
        uncertain = plan.uncertain
        errorText = plan.errorText
        if (plan.close) close()
    }
    // A new start keeps the draft's length, up to midnight; the week's draft block follows.
    function turnStart(minute) {
        const plan = JSON.parse(editorCore.quickCreateTurnStart(startMinute, endMinute, minute))
        startMinute = plan.startMinute
        endMinute = plan.endMinute
        timeEdited(startMinute, endMinute)
    }
    function turnEnd(minute) {
        const plan = JSON.parse(editorCore.quickCreateTurnEnd(startMinute, minute))
        endMinute = plan.endMinute
        timeEdited(startMinute, endMinute)
    }

    onOpened: titleInput.forceActiveFocus(Qt.PopupFocusReason)
    onAboutToHide: if (picker.item?.visible) picker.item.close()
    onClosed: dismissed()

    contentItem: Flickable {
        id: scroll
        clip: true
        contentWidth: width; contentHeight: column.implicitHeight + card.verticalInset * 2
        boundsBehavior: Flickable.StopAtBounds
        ColumnLayout {
            id: column
            anchors { left: parent.left; right: parent.right; top: parent.top
                      leftMargin: card.formInset; rightMargin: card.formInset; topMargin: card.verticalInset }
            spacing: 0
            RowLayout {
                Layout.fillWidth: true; spacing: Theme.space2
                Layout.preferredHeight: Theme.controlMd
                Select {
                    Layout.fillWidth: true; Layout.minimumWidth: 0
                    variant: "inline"; constrainInlineWidth: true; label: qsTr("Calendar")
                    options: card.choices; value: card.calendarKey
                    enabled: card.editing
                    onActivated: key => card.calendarKey = key
                }
                IconButton {
                    text: qsTr("Close event editor"); icon.name: "x"; size: "sm"; kbd: "Esc"
                    enabled: !card.saving
                    onClicked: card.close()
                }
            }
            CalendarTitleInput {
                id: titleInput; objectName: "calendarDraftTitle"
                readOnly: !card.editing
                onAccepted: if (!inputMethodComposing) card.submit()
            }
            CalendarFormRow {
                Layout.topMargin: Theme.space2
                iconName: "calendar"
                Text {
                    visible: !card.allDay
                    Layout.fillWidth: true; Layout.preferredHeight: Theme.controlMd
                    font: Theme.text.label.font; color: Theme.fg
                    textFormat: Text.PlainText; renderType: Text.NativeRendering
                    verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
                    text: Format.locale.toString(card.day, "dddd, MMMM d, yyyy")
                }
                RowLayout {
                    visible: card.allDay
                    // The first button's own padding, so its date lines up with the rows below.
                    Layout.fillWidth: true; Layout.leftMargin: -Theme.space2
                    spacing: 2
                    DayButton {
                        objectName: "calendarDraftStartDate"; pickingStart: true; value: card.day
                        Accessible.name: qsTr("Change start, %1").arg(text)
                    }
                    Label { style: Theme.text.control; text: "–"; color: Theme.fgMuted }
                    DayButton {
                        objectName: "calendarDraftEndDate"; pickingStart: false; value: card.lastDay
                        Accessible.name: qsTr("Change end, %1").arg(text)
                    }
                    Item { Layout.fillWidth: true }
                }
                AllDayCheck {
                    id: allDayCheck; objectName: "calendarDraftAllDay"
                    enabled: card.editing
                    checked: card.allDay
                    onClicked: card.allDay = !card.allDay
                }
            }
            CalendarFormRow {
                // EventTimeStart, EventTimeEnd: each time opens the wheel over itself.
                visible: !card.allDay
                TimeButton {
                    id: startButton; objectName: "calendarDraftStart"; label: qsTr("Start time"); enabled: card.editing
                    minute: card.startMinute; clock: m => card.formatClock(m, false)
                    onTurned: m => card.turnStart(m)
                }
                Label { style: Theme.text.control; text: "–"; color: Theme.fgMuted }
                TimeButton {
                    id: endButton; objectName: "calendarDraftEnd"; label: qsTr("End time"); enabled: card.editing
                    minute: card.endMinute; clock: m => card.formatClock(m, false)
                    first: card.startMinute + 15; last: 1440; lengthFrom: card.startMinute
                    onTurned: m => card.turnEnd(m)
                }
                Label {
                    Layout.fillWidth: true; elide: Text.ElideRight
                    visible: card.validRange; color: Theme.fgMuted; style: Theme.text.caption
                    font.features: { "tnum": 1 }
                    text: Format.eventLength(card.durationMinutes)
                }
            }
            CalendarRecurrence {
                id: repeatForm; objectName: "calendarDraftRecurrence"
                Layout.fillWidth: true; day: card.day; enabled: card.editing
                eventDays: card.allDay ? card.extraDays + 1 : 1
            }
            Rectangle { Layout.fillWidth: true; Layout.topMargin: Theme.space2; Layout.bottomMargin: Theme.space2; implicitHeight: 1; color: Theme.line }
            CalendarFormRow {
                iconName: "mail"
                CalendarGuestInput {
                    id: guestField
                    objectName: "calendarDraftGuests"
                    readOnly: !card.editing
                    organizerEmails: [card.choices.find(c => c.value === card.calendarKey)?.address].filter(Boolean)
                }
            }
            CalendarMeetButton {
                objectName: "calendarDraftMeet"
                added: card.addMeet
                enabled: card.editing
                onClicked: card.addMeet = !card.addMeet
            }
            RowLayout {
                visible: card.waitingForGoogle; Layout.fillWidth: true
                Label { Layout.fillWidth: true; text: qsTr("Waiting for Google…"); color: Theme.fgMuted }
                Button {
                    objectName: "calendarCancelWriteConsent"
                    size: "sm"; variant: "ghost"; text: qsTr("Cancel"); onClicked: card.cancelConsentRequested()
                }
            }
            Label {
                Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.danger
                visible: text.length > 0
                text: card.validationText
            }
            Rectangle { Layout.fillWidth: true; Layout.topMargin: Theme.space2; implicitHeight: 1; color: Theme.line }
            RowLayout {
                Layout.fillWidth: true; Layout.topMargin: Theme.space3
                Item { Layout.fillWidth: true }
                Button {
                    objectName: "calendarDraftSave"
                    variant: "primary"; text: card.uncertain ? qsTr("Retry") : card.guests.length || guestField.pending ? qsTr("Save & invite") : qsTr("Save"); enabled: card.canSave
                    loading: card.saving; loadingLabel: qsTr("Saving…")
                    onClicked: card.submit()
                }
            }
        }
        WheelScroller { flickable: scroll; enabled: scroll.contentHeight > scroll.height }
    }

    Loader {
        id: picker
        active: false
        sourceComponent: DateTimePicker {
            property bool pickingStart: true
            anchor: allDayCheck
            allowPast: true; dateOnly: true; showSendSummary: false
            minimumDate: pickingStart ? new Date(NaN) : card.day
            label: pickingStart ? qsTr("Choose start") : qsTr("Choose end")
            confirmText: qsTr("Apply")
            onAccepted: value => {
                if (pickingStart) card.dayEdited(value)
                else card.extraDays = card.daysTo(value)
            }
        }
    }

    component DayButton: Button {
        id: dayButton
        property bool pickingStart
        property date value
        variant: "ghost"; size: "sm"
        enabled: card.editing
        text: Format.locale.toString(value, "MMM d, yyyy")
        onClicked: card.chooseDay(dayButton, pickingStart)
    }

    // EventCreate's "All day" (.event-all): the box and its muted 12 px label, one control at the
    // end of the date row. A click on the label toggles the box too.
    component AllDayCheck: T.AbstractButton {
        id: toggle
        // The card keeps the state; a click asks it to change.
        checkable: false
        text: qsTr("All day")
        hoverEnabled: true
        focusPolicy: Qt.StrongFocus
        Accessible.role: Accessible.CheckBox
        Accessible.checked: checked
        implicitWidth: implicitContentWidth
        implicitHeight: Theme.controlMd
        contentItem: RowLayout {
            spacing: 5
            Checkbox {
                checkable: false; focusPolicy: Qt.NoFocus
                checked: toggle.checked; enabled: toggle.enabled
                forceState: toggle.down ? "active" : toggle.hovered ? "hover" : ""
                text: toggle.text
                Accessible.ignored: true
                onClicked: toggle.clicked()
            }
            Label {
                style: Theme.text.caption
                color: toggle.hovered && toggle.enabled ? Theme.fg : Theme.fgMuted
                text: toggle.text
            }
        }
        FocusRing { anchors.fill: parent; radius: Theme.radiusXs; visible: toggle.visualFocus }
    }
}
