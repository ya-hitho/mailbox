import QtQuick
import QtQuick.Layouts
import Mailbox
import Mailbox.Ui

CalendarQuickCard {
    id: panel
    objectName: "calendarEventAction"
    CalendarEditorsCore { id: core }
    required property var model
    property var occurrence
    property var openCalendar: url => Qt.openUrlExternally(url)
    property bool handoffFailed: false
    signal completed(string message)
    property string action
    property string scope: "this"
    property string requestId
    property string failure
    property bool saving: false
    property bool waiting: false
    property bool uncertain: false
    readonly property bool deleting: action === "delete"
    readonly property bool removing: action === "remove"
    readonly property bool recurring: occurrence?.recurringInstance === true
    readonly property string responseText: action === "accepted" ? qsTr("Yes") : action === "tentative" ? qsTr("Maybe") : qsTr("No")
    bodyHeight: form.implicitHeight
    blockDismissal: saving

    function begin(anchor, point, event, verb) {
        const plan = JSON.parse(core.eventActionBegin(JSON.stringify(event ?? {}), verb ?? "", model.newEventId()))
        anchorItem = anchor
        anchorPoint = point
        occurrence = event
        action = plan.action
        scope = plan.scope
        requestId = plan.requestId
        saving = false
        waiting = false
        uncertain = false
        failure = ""
        handoffFailed = false
        place()
        open()
        if (plan.autoSubmit) submit()
    }
    function submit() {
        const plan = JSON.parse(core.eventActionSubmit(JSON.stringify({
            saving, occurrence, action, scope, requestId
        })))
        if (!plan.proceed) return
        saving = plan.saving
        failure = plan.failure
        model.actOnEvent(plan.key, plan.etag, plan.action, plan.scope, plan.requestId)
    }
    Connections {
        target: panel.model
        ignoreUnknownSignals: true
        function onWriteConsentChanged(id, value) {
            const plan = JSON.parse(core.eventActionConsent(panel.visible, panel.requestId, id ?? "", value === true))
            if (plan.matches) panel.waiting = plan.waiting
        }
        function onEventCreated(id, error, ambiguous) {
            const plan = JSON.parse(core.eventActionCreated(JSON.stringify({
                visible: panel.visible, requestId: panel.requestId,
                removing: panel.removing, deleting: panel.deleting
            }), id ?? "", error ?? "", ambiguous === true))
            if (!plan.matches) return
            panel.saving = plan.saving
            panel.waiting = plan.waiting
            panel.failure = plan.failure
            panel.uncertain = plan.uncertain
            if (plan.close) {
                panel.close()
                panel.completed(plan.completedKind === "removed" ? qsTr("Removed from your calendar.")
                    : plan.completedKind === "deleted" ? qsTr("Event deleted.") : qsTr("Response sent."))
            }
        }
    }
    onOpened: cancel.forceActiveFocus(Qt.PopupFocusReason)
    onClosed: {
        if (anchorItem?.visible) anchorItem.forceActiveFocus(Qt.PopupFocusReason)
        anchorItem = null
        anchorPoint = null
    }
    contentItem: Flickable {
        id: scroller
        clip: true
        contentWidth: width
        contentHeight: form.implicitHeight + 28
        boundsBehavior: Flickable.StopAtBounds
        ColumnLayout {
            id: form
            anchors { left: parent.left; right: parent.right; top: parent.top; leftMargin: 22; rightMargin: 22; topMargin: 14 }
            spacing: 9
            Label { Layout.fillWidth: true; style: Theme.text.title; text: panel.removing ? qsTr("Remove from my calendar?") : panel.deleting ? qsTr("Delete event?") : qsTr("Respond %1?").arg(panel.responseText) }
            Label { Layout.fillWidth: true; wrapMode: Text.WordWrap; text: panel.occurrence?.title ?? "" }
            Select {
                objectName: "calendarActionScope"
                visible: panel.recurring && !panel.removing
                enabled: !panel.saving && !panel.uncertain
                Layout.fillWidth: true
                label: qsTr("Apply to")
                options: {
                    const list = [{ value: "this", label: qsTr("This event") }]
                    list.push({ value: "following", label: qsTr("This and following events") })
                    list.push({ value: "all", label: qsTr("All events in the series") })
                    return list
                }
                value: panel.scope
                onActivated: value => panel.scope = value
            }
            Label {
                Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.fgMuted
                visible: text.length > 0
                text: panel.waiting ? qsTr("Waiting for Google…")
                    : panel.removing ? qsTr("This removes only this event from your calendar. The organizer may see a declined response.")
                    : panel.deleting && panel.occurrence?.guests?.some(g => g.status !== "organizer") ? qsTr("Guests will receive a cancellation.")
                    : panel.occurrence?.recurringInstance == null ? qsTr("Changes apply only to this event.") : ""
            }
            Label {
                Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.danger
                visible: panel.failure.length > 0; text: panel.failure
            }
            Button {
                visible: !!panel.failure && panel.scope === "following" && !panel.removing
                variant: "ghost"; icon.name: "external"; text: qsTr("Open in Google Calendar")
                onClicked: panel.handoffFailed = !panel.openCalendar(panel.occurrence?.webUrl || "https://calendar.google.com/calendar/")
            }
            Label {
                visible: panel.handoffFailed; Layout.fillWidth: true; wrapMode: Text.WordWrap
                color: Theme.danger; text: qsTr("Could not open Google Calendar.")
            }
            RowLayout {
                Layout.fillWidth: true
                Item { Layout.fillWidth: true }
                Button { id: cancel; variant: "ghost"; text: panel.waiting ? qsTr("Cancel sign-in") : qsTr("Cancel"); enabled: panel.waiting || !panel.saving; onClicked: panel.waiting ? panel.model.cancelConsent() : panel.close() }
                Button {
                    objectName: "calendarActionConfirm"
                    variant: panel.deleting || panel.removing ? "danger" : "primary"
                    enabled: !panel.saving; loading: panel.saving
                    text: panel.uncertain ? qsTr("Retry") : panel.removing ? qsTr("Remove") : panel.deleting ? qsTr("Delete") : qsTr("Send response")
                    onClicked: panel.submit()
                }
            }
        }
        WheelScroller { flickable: scroller; enabled: scroller.contentHeight > scroller.height }
    }
}
