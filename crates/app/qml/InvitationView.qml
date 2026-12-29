import QtQuick
import QtQuick.Layouts
import QtQml.Models
import Mailbox
import Mailbox.Ui

// The invitation card of one message: the engine's data (InvitationModel) and the
// person's day (the calendar's day layout) as the card's state. Yes, Maybe and No call
// `answer_invitation`; the REPLY waits the undo-send time, so a changed answer sends one mail.
ColumnLayout {
    id: root
    CalendarEditorsCore { id: core }

    property real messageId: -1
    property real accountId: -1
    readonly property var account: shown ? (JSON.parse(MailService.accountsJson || "[]").find(a => a.id === accountId) ?? null) : null
    property int accountTone: account?.tone ?? 1
    property string accountName: account?.name ?? ""
    property bool offline: false
    // The engine bridge: load(message, account), answer(value), json, answerFailed(text, retry).
    // A test can put its own here.
    property var model: InvitationModel {}
    readonly property var invite: model.json ? JSON.parse(model.json) : null
    // Why the last answer did not go (answerFailed), until the next one.
    property string refusal
    // The engine refused the answer for good (artboard InvitationStates "cannot"): the answer
    // locks until another message shows. Any other failure can go again.
    property bool refused: false
    // The answer picked last, shown until the engine's data says it.
    property string asked
    onInviteChanged: {
        const plan = JSON.parse(core.invitationAnswerPlan("inviteChanged", "", true))
        asked = plan.asked
    }
    property var day: null
    readonly property var card: cardLoader.item

    signal linkActivated(string link)
    signal openCalendarRequested()

    // MessageCard keeps no place for a message without an invitation.
    readonly property bool shown: invite !== null
    spacing: 0

    property bool completed: false
    onMessageIdChanged: if (completed) reload()
    onAccountIdChanged: if (completed) reload()
    Component.onCompleted: {
        completed = true
        reload()
    }
    function reload() {
        const plan = JSON.parse(core.invitationAnswerPlan("reload", "", true))
        refusal = plan.refusal
        refused = plan.refused
        model.load(messageId, accountId)
    }

    Connections {
        target: root.model
        // The answer did not go: the card shows the answer it had before.
        function onAnswerFailed(text, retry) {
            const plan = JSON.parse(core.invitationAnswerPlan("answerFailed", text ?? "", retry === true))
            root.refusal = plan.refusal
            root.refused = plan.refused
            root.asked = plan.asked
        }
    }

    // The person's events on the invitation's day, for the day view and the conflict line.
    // Made only for an event with a time: a message without one costs no calendar model.
    readonly property string date: invite?.kind === "event" && invite.startMs ? Qt.formatDate(new Date(invite.startMs), "yyyy-MM-dd") : ""
    Instantiator {
        active: root.date !== ""
        delegate: CalendarWeekModel {
            Component.onCompleted: prefetch(root.date, "day", "", "[]")
            readonly property string date: root.date
            onDateChanged: prefetch(date, "day", "", "[]")
            onRangeReady: (start, mode) => {
                if (start !== date || mode !== "day") return
                const json = cachedRange(date, "day", "", "[]")
                root.day = json ? JSON.parse(json) : null
            }
        }
    }

    Loader {
        id: cardLoader
        Layout.fillWidth: true
        active: root.shown
        visible: active
        sourceComponent: InvitationCard {
            card: root.invite ? root.state(root.invite, root.day, MailService.nowMs > 0 ? MailService.nowMs : Date.now()) : ({})
            onAnswered: value => {
                const plan = JSON.parse(core.invitationAnswerPlan("answered", value ?? "", true))
                root.refusal = plan.refusal
                root.asked = plan.asked
                root.model.answer(value)
            }
            onOpenCalendarClicked: root.openCalendarRequested()
            onLinkActivated: link => root.linkActivated(link)
        }
    }

    function name(person) { return person ? person.name || person.email : "" }
    // "2 PM", "2:30 PM".
    function clock(date) {
        return Format.locale.toString(date, date.getMinutes() === 0 ? "h AP" : "h:mm AP")
    }
    // "2–3 PM", "11 AM–12 PM": the AM or PM shows once when both ends share it.
    function span(start, end, dash) {
        let from = clock(start)
        const to = clock(end)
        const suffix = to.match(/\s+(AM|PM)$/i)
        if (suffix && from.endsWith(suffix[0])) from = from.slice(0, -suffix[0].length)
        return from + dash + to
    }
    function weekly(c) { return core.invitationWeekly(JSON.stringify(c ?? {})) }
    function when(c, start, end) {
        const plan = JSON.parse(core.invitationWhen(JSON.stringify(c ?? {})))
        if (plan.kind === "allDay")
            return qsTr("%1 · All day").arg(new Date(c.startDate + "T12:00:00").toLocaleDateString(Format.locale, "dddd, MMMM d"))
        const time = span(start, end, "–")
        if (plan.kind === "weekly") return qsTr("%1s · %2").arg(start.toLocaleDateString(Format.locale, "dddd")).arg(time)
        return start.toLocaleDateString(Format.locale, "dddd, MMMM d") + " · " + time
    }
    function repeat(c, start) {
        const plan = JSON.parse(core.invitationRepeat(JSON.stringify(c ?? {})))
        if (plan.kind === "none") return ""
        if (plan.kind === "weekly") return qsTr("Every %1 from %2").arg(start.toLocaleDateString(Format.locale, "dddd"))
            .arg(start.toLocaleDateString(Format.locale, "MMMM d"))
        return qsTr("Repeats from %1").arg(start.toLocaleDateString(Format.locale, "MMMM d"))
    }
    function invited(c, verb) {
        const who = "**" + name(c.organizer) + "**"
        if (c.others === 0) return verb ? qsTr("%1 invited you").arg(who) : who
        const others = c.others === 1 ? qsTr("1 other") : qsTr("%1 others").arg(c.others)
        return verb ? qsTr("%1 invited you and %2").arg(who).arg(others) : qsTr("%1 and %2").arg(who).arg(others)
    }
    function notice(c) {
        const plan = JSON.parse(core.invitationNotice(JSON.stringify(c ?? {})))
        if (!plan) return null
        const org = "**" + name(c.organizer) + "**"
        if (plan.kind === "cancel")
            return { icon: "x", text: qsTr("%1 cancelled this event. It is removed from your calendar.").arg(org) }
        if (plan.kind === "reply") {
            const said = { yes: qsTr("%1 said yes."), maybe: qsTr("%1 said maybe."), no: qsTr("%1 said no.") }[plan.answer]
            return said ? { icon: plan.answer === "yes" ? "check" : "info", tone: plan.answer === "yes" ? "success" : "",
                            text: said.arg("**" + name(plan.person) + "**") } : null
        }
        if (plan.kind === "older") return { icon: "info", text: qsTr("A newer update came later. This is the event as it is now.") }
        if (plan.kind === "organizerChanged") return { icon: "info", text: qsTr("%1 is now the organizer of this event.").arg(org) }
        if (plan.kind === "updated") return { icon: "info", text: plan.answer === "" ? qsTr("%1 changed this event. Answer again.").arg(org)
                                                                                     : qsTr("%1 changed this event.").arg(org) }
        return null
    }
    function status(c, ended) {
        const plan = JSON.parse(core.invitationStatus(JSON.stringify({ c, refusal, offline, ended: !!ended })))
        if (!plan) return null
        switch (plan.kind) {
        case "refusal": return { icon: "info", text: refusal }
        case "ended": return { icon: "clock", text: qsTr("This event has ended.") }
        case "queuedOffline": return { icon: "wifi-off", text: qsTr("Sends when you are online") }
        case "sending": return { icon: "spinner", tone: "busy", text: qsTr("Sending…") }
        case "failed": return { icon: "alert", tone: "danger", text: qsTr("Not sent. %1").arg(plan.reason) }
        case "sentWeekly": return { icon: "check", tone: "success",
            text: qsTr("Sent. Your answer is for every %1.").arg(new Date(plan.startMs).toLocaleDateString(Format.locale, "dddd")) }
        case "sent": return { icon: "check", tone: "success", text: qsTr("Sent to %1").arg(name(plan.organizer)) }
        case "answered": return { icon: "check", text: qsTr("You answered in another app") }
        }
        return null
    }
    // The day view: the invitation and the person's timed events around it, one or two columns.
    function agenda(c, start, end, day, answer, pending) {
        const hours = d => d.getHours() + d.getMinutes() / 60
        const plan = JSON.parse(core.invitationAgenda(JSON.stringify({
            c, events: day?.events ?? [],
            startHours: hours(start), endHours: hours(end),
            answer: answer || "", pending: pending === true
        })))
        if (!plan || plan.exists !== true) return null
        const items = plan.others.map(o => {
            const e = o.event
            const item = { title: e.title, time: span(new Date(e.startMs), new Date(e.endMs), " – "),
                           start: o.start, end: o.end, tone: e.tone, shade: e.shade,
                           response: e.response, pending: e.pending }
            if (o.cols !== undefined) { item.cols = o.cols; item.col = o.col }
            return item
        })
        const mine = { title: c.title, time: span(start, end, " – "),
                       start: plan.mine.start, end: plan.mine.end, tone: accountTone,
                       response: plan.mine.response, pending }
        if (plan.mine.cols !== undefined) { mine.cols = plan.mine.cols; mine.col = plan.mine.col }
        const events = plan.cancel ? items : items.concat([mine])
        const clash = plan.clash && plan.clashIndex >= 0 ? items[plan.clashIndex] ?? null : null
        return { agenda: { day: start.toLocaleDateString(Format.locale, "ddd, MMM d"),
                           from: plan.from, to: plan.to, px: plan.px, events }, clash }
    }
    function state(c, day, now) {
        const early = core.invitationEarlyKind(JSON.stringify(c ?? {}))
        switch (early) {
        case "notVouched":
            return { slim: true, icon: "shield-off", tone: "warning",
                     text: qsTr("Mailbox cannot confirm that this invitation is from its organizer."),
                     sub: qsTr("Your calendar is not changed. The invitation file is under the message.") }
        case "notInvited":
            return { slim: true, icon: "info", text: qsTr("This invitation is for other people. You are not a guest."),
                     sub: qsTr("Your calendar is not changed.") }
        case "unusable":
            return { slim: true, icon: "info", text: qsTr("Mailbox cannot read this invitation."),
                     sub: qsTr("The invitation file is under the message.") }
        }
        const start = c.allDay ? new Date(c.startDate + "T00:00:00") : new Date(c.startMs)
        const end = c.allDay ? new Date(c.endDate + "T00:00:00") : new Date(c.endMs)
        const plan = JSON.parse(core.invitationState(JSON.stringify({
            c, now, asked, refused,
            endMs: isNaN(end.getTime()) ? null : end.getTime()
        })))
        const pending = plan.pending
        const answer = plan.answer
        const around = agenda(c, start, end, day, answer, pending)
        const words = { yes: qsTr("yes"), maybe: qsTr("maybe"), no: qsTr("no"), none: qsTr("no answer") }
        const tally = plan.tallyKeys.map(key => [String(c.tally ? (c.tally[key] ?? 0) : 0), words[key]])
        return {
            title: c.title || qsTr("(No title)"),
            mon: start.toLocaleDateString(Format.locale, "MMM"),
            day: start.toLocaleDateString(Format.locale, "d"),
            when: when(c, start, end),
            place: c.location,
            video: plan.cancelled ? "" : c.joinName,
            videoUrl: c.joinUrl,
            repeat: repeat(c, start),
            who: plan.reply ? "" : invited(c, !plan.cancelled),
            sentBy: c.sentBy ? qsTr("Sent by **%1** on behalf of %2").arg(c.sentBy).arg(name(c.organizer)) : "",
            tally: plan.reply && tally.length > 0 ? tally : null,
            calendar: plan.cancelled || plan.reply ? null : { tone: accountTone, text: accountName },
            conflict: around?.clash ? qsTr("Same time as “%1”").arg(around.clash.title) : "",
            notice: notice(c),
            status: plan.cancelled ? null : status(c, plan.ended),
            answer,
            disabled: plan.disabled,
            cancelled: plan.cancelled,
            reply: plan.reply,
            bar: plan.bar,
            openCal: plan.openCal,
            agenda: around?.agenda ?? null,
        }
    }
}
