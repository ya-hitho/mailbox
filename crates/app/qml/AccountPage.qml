import QtQuick
import QtQuick.Layouts
import Mailbox
import Mailbox.Ui

// Settings › Accounts › one account (Mailbox Screens, page Settings; the fix cards from artboards
// FixOutlookImap, FixFastmailPlan, FixAdminConsent and FixBridgeCert): "‹ Accounts", the avatar,
// name and address, then the groups Account (name, color), Sign-in (the provider's rows, a fix
// card, the paused services), the sending groups (AccountSending: your name, aliases,
// signatures), Notifications (a link to the account's choice) and Remove. The owner saves:
//     AccountPage { account: …; accounts: …; onRenamed: name => …; onColorChosen: tone => … }
// Name: Enter or leaving the field saves; Enter on an empty field says "Enter a name." and keeps
// the focus; leaving it empty, or Esc, puts the saved name back with no error.
SettingsPage {
    id: root

    // The account page's derived state, fix and bridge transitions, action rules, service kinds,
    // archive choices and name-edit validation live in Mailbox's AccountPageCore
    // (`crates/app-core/src/account_page.rs`). QML keeps the item tree, layouts, animations,
    // loaders, dialogs, timers, focus calls, localized text and imperative UI actions.
    AccountPageCore { id: core }

    // { id, tone, name, address, provider: google | microsoft | fastmail | icloud | yahoo |
    // proton | generic, providerName, signIn: google | microsoft | password, server, mailHost,
    // sendHost, mailPort, sendPort, calendar, help: { settings, plans } } (MailService.accountsJson).
    required property var account
    // Every account, for the marks in use.
    required property var accounts
    // "Sign in again" runs.
    property bool signingIn: false
    // The account's issuer ended its sign-in: "Sign in again" is the primary action.
    property bool signInExpired: false
    // The account's sync state, with its `fix` and `blocked` (MailService.accountStatesJson),
    // or null.
    property var syncState: null
    // The browser sign-in waits for Microsoft (its page is open at `signInUrl`).
    property bool signInWaiting: false
    property string signInUrl
    // The account's notification choice, as the New mail row says it.
    property string notifyText
    // The account's calendars, for the Services row.
    property int calendars: 0

    readonly property string accountJson: JSON.stringify(root.account ?? null)
    readonly property string accountsJson: JSON.stringify(root.accounts ?? [])
    readonly property string syncJson: JSON.stringify(root.syncState ?? null)
    readonly property var accountKind: JSON.parse(core.accountKind(root.accountJson))
    readonly property var accountMark: JSON.parse(core.accountMark(root.accountJson))
    readonly property var usedMarksData: JSON.parse(core.usedMarks(root.accountsJson, root.account?.id ?? -1))
    readonly property var syncFacts: JSON.parse(core.syncFacts(root.syncJson))

    // The card for what the account needs: outlookImap | fastmailPlan |
    // adminConsent | bridgeCert, else "". A fix that runs keeps its card: the account syncs (no card)
    // before it answers.
    property string fix: ""
    readonly property string liveFix: syncFacts.liveFix
    onLiveFixChanged: {
        const plan = JSON.parse(core.fixAfterLive(liveFix, checking, signingIn))
        if (plan.apply) fix = plan.value
    }
    onSigningInChanged: {
        const plan = JSON.parse(core.fixAfterSigning(signingIn, checking, liveFix))
        if (plan.apply) fix = plan.value
    }
    readonly property var blocked: syncFacts.blocked
    // A Microsoft account sends through Microsoft: its organization turned off SMTP
    // (FixSmtpOff). Information only: the Sending row says it.
    readonly property bool graphSend: syncFacts.graphSend
    // The card's step: "" | password (Fastmail's field is open) | checking | refused |
    // offline | failed (the answers of fixFinished).
    property string fixStep: ""
    // When "Try again" was last answered, for "Checked at …".
    property string checkedAt: ""
    readonly property bool checking: fixStep === "checking"
    onFixChanged: if (core.fixClearsStep(fix)) fixStep = ""
    // FixBridgeCert: the certificates (MailService.bridgeCertificates: { was, now, launcher }),
    // and "Do not trust" (the block stays; the mail view's banner goes).
    property var bridgeFacts: null
    readonly property bool declined: syncFacts.declined
    readonly property bool bridgeFailed: core.bridgeFailed(fix, fixStep)
    readonly property var bridgeCardData: JSON.parse(core.bridgeCardInfo(bridgeFailed, declined))
    readonly property var fixCardData: JSON.parse(core.fixCardInfo(accountJson, fix, fixStep, signInWaiting))
    readonly property var signInData: JSON.parse(core.signInView(accountJson, syncJson, fix, signInExpired, signInWaiting, bridgeFailed))
    readonly property var servicesData: JSON.parse(core.servicesView(accountJson, syncJson, fix, bridgeFailed, calendars))
    // The card that shows: the Bridge card or the others.
    readonly property Item card: core.cardKind(fix) === "bridge" ? bridgeCard : fixCard

    readonly property bool google: accountKind.google
    readonly property bool microsoft: accountKind.microsoft
    readonly property bool proton: accountKind.proton
    readonly property bool imap: accountKind.imap
    readonly property string providerName: account.providerName || root.providerLabel(accountKind.providerKind)
    // The other accounts' names by color, for the swatches' tooltips, and their marks.
    readonly property var usedBy: usedMarksData.usedBy
    readonly property var usedMarks: usedMarksData.usedMarks

    // For tst_Settings.qml.
    readonly property alias nameField: nameField
    readonly property alias swatches: swatches
    readonly property alias iconPicker: iconPicker
    readonly property Item signInButton: {
        const target = core.signInButtonTarget(root.fix, root.microsoft)
        if (target === "fixAction1") return root.card.actionButton(1)
        if (target === "fixAction0") return root.card.actionButton(0)
        if (target === "microsoft") return microsoftSignIn
        return signIn
    }
    readonly property alias microsoftSignInRow: microsoftSignInRow
    readonly property alias removeButton: remove
    readonly property alias fixCard: fixCard
    readonly property alias bridgeCard: bridgeCard
    readonly property alias passwordField: passwordField
    readonly property alias approvalLink: approvalLink
    readonly property alias services: services
    readonly property alias sending: sending

    signal renamed(string name)
    // The icon library's search: query → [{ name, label, path }] (MailService.searchIcons).
    property var iconSearch: query => []
    signal colorChosen(int tone)
    // An icon from the library; "" for the first letter.
    signal iconChosen(string name)
    // General › Gravatar photos: the picker offers a fetch only while it is on.
    property bool gravatar: false
    property bool avatarFetching: false
    property string avatarNote: ""
    readonly property real avatarAccountId: account?.id ?? -1
    onAvatarAccountIdChanged: {
        const plan = JSON.parse(core.avatarReset())
        avatarFetching = plan.avatarFetching
        avatarNote = plan.avatarNote
    }
    signal avatarUsed()
    signal avatarFileChosen(string file)
    signal avatarCleared()
    signal avatarFetchRequested()
    // "Show in Unified Inbox" turned on or off (`account.unified`).
    signal unifiedToggled(bool on)
    // The "Archive folder" choice (MailService.archiveFolders): { automatic, chosen: { id, name }
    // or null, gone, folders: [{ id, name }] }; null while it is read. It shows where the account
    // has `archivePicker`.
    property var archiveFacts: null
    // A folder chosen by its remote id; "" for Automatic.
    signal archiveFolderChosen(string id)
    // The choices: Automatic with the folder Mailbox found, the chosen folder when it left the
    // server, then the account's folders. A name that two folders share shows the folder's path.
    readonly property var archiveOptions: {
        const items = JSON.parse(core.archiveOptions(JSON.stringify(root.archiveFacts ?? null)))
        return items.map(o => {
            const label = o.kind === "automaticFound" ? qsTr("Automatic · %1").arg(o.name)
                : o.kind === "automaticNone" ? qsTr("Automatic · None")
                : o.kind === "gone" ? qsTr("%1 · Not on the server").arg(o.name)
                : o.name
            const option = { value: o.value, label: label }
            if (o.kind === "folder") option.detail = o.detail
            if (o.disabled) option.disabled = true
            return option
        })
    }
    readonly property var archiveRowData: JSON.parse(core.archiveRow(JSON.stringify(root.archiveFacts ?? null)))
    readonly property alias archiveSelect: archiveSelect
    // Sending (AccountSending): the name people see, an alias added, renamed or removed, a
    // signature, Gmail's list.
    signal senderNameSaved(string name)
    signal identitySaved(string address, string name)
    signal identityRemoved(string address)
    signal signatureSwitchesSaved(string address, bool forReplies, bool aboveQuote)
    signal signatureRemoved(string address)
    // The signature window for `address`, which starts from `name`.
    signal signatureWindowRequested(string address, string name)
    signal importClicked()
    // Gmail's list is read.
    property bool importing: false
    signal signInAgain()
    signal removeClicked()
    signal openNotifications()
    // The card's actions: a page of the provider; Cancel while the browser waits; a new app
    // password; "Try again" on the blocked services.
    signal openUrl(string url)
    signal cancelSignIn()
    signal changePassword(string password)
    signal retryBlocked()
    // FixBridgeCert's actions.
    // `fingerprint`: the new certificate the card shows; the backend trusts only that one.
    signal trustCertificate(string fingerprint)
    signal declineCertificate()
    signal openBridge()

    // Focus on the card's first action (the banner's "Fix" opens this page). The Bridge card
    // makes its buttons again when its facts come (Open Bridge or not): the focus waits for them.
    property bool focusWaits: false
    function focusFix() {
        const plan = JSON.parse(core.focusFix(root.fix, root.bridgeFacts === null))
        focusWaits = plan.wait
        if (plan.focusFirst) {
            const button = card.actionButton(0)
            if (button) button.forceActiveFocus(Qt.TabFocusReason)
        }
    }
    onBridgeFactsChanged: if (core.focusFixResume(focusWaits, bridgeFacts === null)) Qt.callLater(focusFix)
    // The answer to changePassword, retryBlocked or the sign-in again of a card.
    function fixAnswered(state) {
        checkedAt = new Date().toLocaleTimeString(Format.locale, Locale.ShortFormat)
        const plan = JSON.parse(core.fixAnswered(state, liveFix, fix))
        fixStep = plan.fixStep
        if (plan.setFix) fix = plan.fix
        if (plan.focus === "fix") focusFix()
        else if (plan.focus === "password") Qt.callLater(() => passwordField.input.forceActiveFocus(Qt.OtherFocusReason))
        else if (plan.focus === "firstAction") Qt.callLater(() => {
            if (card.actionButton(0)) card.actionButton(0).forceActiveFocus(Qt.TabFocusReason)
        })
    }
    function openPassword() {
        const plan = JSON.parse(core.openPassword())
        fixStep = plan.fixStep
        if (plan.clearPassword) passwordField.text = ""
        if (plan.focus === "password") Qt.callLater(() => passwordField.input.forceActiveFocus(Qt.OtherFocusReason))
    }
    function submitPassword() {
        if (!core.canSubmitPassword(passwordField.text, root.checking)) return
        fixStep = "checking"
        changePassword(passwordField.text)
    }
    function closePassword() {
        const plan = JSON.parse(core.closePassword())
        fixStep = plan.fixStep
        if (plan.clearPassword) passwordField.text = ""
        if (plan.focus === "firstAction") Qt.callLater(() => fixCard.actionButton(0)?.forceActiveFocus(Qt.OtherFocusReason))
    }

    // Saves a changed name; an empty one is refused (`enter`) or put back (leaving the field).
    function commitName(enter) {
        const plan = JSON.parse(core.commitName(nameField.text, root.account.name ?? "", !!enter))
        if (plan.action === "error") {
            nameField.error = qsTr("Enter a name.")
            return
        }
        nameField.error = ""
        if (plan.action === "restore") restoreName()
        else if (plan.action === "save") root.renamed(plan.name)
    }
    // "graduation-cap" reads "Graduation cap"; a version suffix goes ("gamepad-2": "Gamepad").
    function iconLabel(name) { return core.iconLabel(name ?? "") }
    function restoreName() {
        const plan = JSON.parse(core.restoreName(root.account.name ?? ""))
        nameField.error = plan.error
        nameField.text = plan.text
    }

    // Localized mapping of the kinds and labels AccountPageCore returns.
    function providerLabel(kind) {
        if (kind === "google") return qsTr("Google")
        if (kind === "microsoft") return qsTr("Microsoft")
        if (kind === "fastmail") return qsTr("Fastmail")
        if (kind === "icloud") return qsTr("iCloud")
        if (kind === "yahoo") return qsTr("Yahoo")
        if (kind === "proton") return qsTr("Proton Mail Bridge")
        return qsTr("IMAP")
    }
    function fixTitle(kind) {
        if (kind === "imapStillOff") return qsTr("IMAP is still off")
        if (kind === "turnOnImap") return qsTr("Turn on IMAP in Outlook settings")
        if (kind === "fastmailPlan") return qsTr("Your plan may not allow mail apps")
        if (kind === "notApproved") return qsTr("Not approved yet")
        return qsTr("Approve Mailbox again")
    }
    function fixSubtitle(kind, time) {
        if (kind === "outlookWait") return qsTr("Outlook can take a few minutes to turn it on. Wait, then sign in again.")
        if (kind === "checkedAt") return qsTr("Checked at %1.").arg(time)
        return ""
    }
    function fixHeadAction(kind) {
        if (kind === "outlookSettings") return qsTr("Open Outlook settings")
        if (kind === "fastmailPlans") return qsTr("Open Fastmail plans")
        return ""
    }
    function fixText(kind) {
        if (kind === "fastmail") return qsTr("Fastmail Basic does not allow mail apps. If your plan is Basic, change to Standard or Professional. If not, make a new app password.")
        if (kind === "adminRefused") return qsTr("Sign in again and approve Mailbox, or ask your admin to open the link. Then click Try again.")
        if (kind === "admin") return qsTr("Sign in again and approve Mailbox. If your organization lets only an admin approve apps, send this link to your IT admin, then click Try again.")
        return ""
    }
    function fixSteps(kind) {
        if (kind !== "outlookImap") return []
        return [
            [qsTr("In Outlook on the web, open "), { path: qsTr("Settings › Mail › Forwarding and IMAP") }, "."],
            [qsTr("Turn on "), { strong: qsTr("Let devices and apps use IMAP") }, qsTr(", then click Save.")],
            qsTr("Come back here and click Sign in again.")
        ]
    }
    function fixActionLabel(kind) {
        if (kind === "openBrowserAgain") return qsTr("Open the browser again")
        if (kind === "cancel") return qsTr("Cancel")
        if (kind === "signInAgain") return qsTr("Sign in again")
        if (kind === "signIn") return qsTr("Sign in")
        return qsTr("Try again")
    }
    function fixActionLoading(kind) {
        if (kind === "signingIn") return qsTr("Signing in…")
        if (kind === "checking") return qsTr("Checking…")
        return ""
    }
    function fixActionObjects(actions) {
        return actions.map(a => {
            const button = {
                label: root.fixActionLabel(a.kind),
                icon: a.icon,
                primary: a.primary,
                ghost: a.ghost
            }
            const loading = root.fixActionLoading(a.loadingKind)
            if (loading !== "") button.loadingLabel = loading
            return button
        })
    }
    function passwordError(kind) {
        if (kind === "refused") return qsTr("Fastmail did not accept it. Check your plan, or make a new app password.")
        if (kind === "offline") return qsTr("Mailbox could not reach Fastmail. Check your connection, then try again.")
        if (kind === "failed") return qsTr("Fastmail could not sync. Try again later.")
        return ""
    }
    function bridgeTitle(kind) { return kind === "failed" ? qsTr("Bridge did not answer") : "" }
    function bridgeSubtitle(kind) { return kind === "failed" ? qsTr("Mailbox saved the new certificate.") : "" }
    function bridgeText(kind) {
        if (kind === "failed") return qsTr("Start Bridge on this computer, then click Try again.")
        if (kind === "declined") return qsTr("You did not trust the new certificate, so %1 stays paused. Trust it here when you know that Bridge made it.").arg(root.account.name)
        return qsTr("Bridge has a new certificate, so Mailbox stopped. This is normal after you reinstall or reset Bridge. If you did neither, do not trust it.")
    }
    function bridgeActionObject(action) {
        const label = action.kind === "retry" ? qsTr("Try again")
            : action.kind === "trust" ? qsTr("Trust the new certificate")
            : action.kind === "openBridge" ? qsTr("Open Bridge")
            : qsTr("Do not trust")
        const out = {
            label: label,
            icon: action.icon,
            primary: action.primary,
            ghost: action.ghost,
            disabled: action.disabled,
            tooltip: action.tooltipKind === "notReadYet" ? qsTr("Mailbox has not read the new certificate yet.") : ""
        }
        if (action.loadingKind === "checking") out.loadingLabel = qsTr("Checking…")
        else if (action.loadingKind === "connecting") out.loadingLabel = qsTr("Connecting to Bridge…")
        return out
    }
    function serviceName(kind) {
        if (kind === "sending") return qsTr("Sending")
        if (kind === "calendar") return qsTr("Calendar")
        return qsTr("Mail")
    }
    function pausedText(reason) {
        if (reason === "fastmail") return qsTr("paused until you sign in")
        if (reason === "outlook") return qsTr("paused: IMAP is off in Outlook")
        if (reason === "bridgeNotRunning") return qsTr("paused: Bridge is not running")
        if (reason === "bridgeDeclined") return qsTr("paused: certificate not trusted")
        if (reason === "bridgeChanged") return qsTr("paused: Bridge certificate changed")
        return qsTr("paused until Mailbox is approved")
    }
    function serviceDetail(s) {
        if (s.detailKind === "paused") return root.pausedText(s.reason)
        if (s.detailKind === "bridge") return qsTr("Bridge · %1:%2").arg(s.host).arg(s.port)
        if (s.detailKind === "protonCalendar") return qsTr("Proton does not share its calendar with mail apps")
        if (s.detailKind === "graphSend") return qsTr("through Microsoft: your organization turned off SMTP")
        if (s.detailKind === "calendars") return s.count === 1 ? qsTr("1 calendar") : qsTr("%1 calendars").arg(s.count)
        return s.text
    }
    function serviceRow(s) {
        const row = { name: root.serviceName(s.nameKind), detail: root.serviceDetail(s) }
        if (s.state !== "") row.state = s.state
        return row
    }

    title: account.name
    lede: account.address + " · " + providerName
    back: qsTr("Accounts")
    // The account's mark at 40 px, as the rail's disc: a live view of its color and icon.
    heading: Rectangle {
        objectName: "accountDisc"
        implicitWidth: 40
        implicitHeight: 40
        radius: 20
        color: root.accountMark.hasAvatar ? "transparent" : Theme.accountColor(root.account.tone)
        Avatar {
            visible: root.accountMark.hasAvatar
            anchors.fill: parent
            size: 40
            name: root.account.name
            photoSource: root.account.avatar ?? ""
        }
        Icon {
            visible: root.accountMark.showIcon
            anchors.centerIn: parent
            path: root.account.iconPath ?? ""
            size: 20
            stroke: 2
            color: Theme.pageGround
        }
        Label {
            visible: root.accountMark.showLetter
            anchors.centerIn: parent
            style: Theme.text.subtitle
            color: Theme.pageGround
            text: root.accountMark.letter
        }
    }

    SettingGroup {
        title: qsTr("Account")
        SettingCard {
            SettingRow {
                title: qsTr("Name")
                description: qsTr("Mailbox shows it with the account’s color and icon.")
                TextField {
                    id: nameField
                    Layout.preferredWidth: Theme.px(240)
                    label: qsTr("Account name")
                    hideLabel: true
                    text: root.account.name
                    onTextChanged: if (core.nameErrorClears(text)) error = ""
                    // Esc puts the saved name back here, and does not close Settings.
                    Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Escape
                        && core.nameEscapeAccepts(nameField.text, root.account.name ?? "", nameField.error)
                    Keys.onEscapePressed: root.restoreName()
                    Connections {
                        target: nameField.input
                        function onAccepted() { root.commitName(true) }
                        function onActiveFocusChanged() { if (!nameField.input.activeFocus) root.commitName(false) }
                    }
                }
            }
            SettingRow {
                title: qsTr("Color")
                description: qsTr("A color in use shows which account has it. Choosing it swaps the colors.")
                ColorSwatches {
                    id: swatches
                    label: qsTr("Color for %1").arg(root.account.name)
                    value: root.account.tone
                    usedBy: root.usedBy
                    usedMarks: root.usedMarks
                    onChosen: tone => root.colorChosen(tone)
                }
            }
            SettingRow {
                title: qsTr("Icon")
                description: qsTr("Shows in the rail and the sidebar, and in the mail list when the list shows icons or avatars. Fetching a photo sends a hash of your address to Gravatar.")
                note: root.avatarNote
                AccountIconPicker {
                    id: iconPicker
                    tone: root.account.tone
                    icon: root.account.icon ?? ""
                    iconPath: root.account.iconPath ?? ""
                    letter: root.account.letter ?? ""
                    accountName: root.account.name
                    iconLabel: root.iconLabel(root.account.icon ?? "")
                    avatar: root.account.avatar ?? ""
                    savedAvatar: root.account.savedAvatar ?? ""
                    avatarFetching: root.avatarFetching
                    gravatar: root.gravatar
                    search: root.iconSearch
                    onChosen: name => {
                        root.avatarNote = ""
                        root.iconChosen(name)
                    }
                    onPhotoChosen: {
                        root.avatarNote = ""
                        root.avatarUsed()
                    }
                    onPhotoFileChosen: file => {
                        root.avatarNote = ""
                        root.avatarFileChosen(file)
                    }
                    onPhotoFetchRequested: {
                        root.avatarNote = ""
                        root.avatarFetchRequested()
                    }
                    onPhotoRemoved: {
                        root.avatarNote = ""
                        root.avatarCleared()
                    }
                }
            }
            SettingRow {
                visible: root.accounts.length > 1
                title: qsTr("Show in Unified Inbox")
                description: qsTr("When this is off, the account’s mail is not in the all-account mailboxes, their counts or new-mail notifications.")
                Switch {
                    objectName: "accountUnifiedSwitch"
                    text: qsTr("Show %1 in Unified Inbox").arg(root.account.name)
                    hideLabel: true
                    checked: root.accountKind.unified
                    onToggled: root.unifiedToggled(checked)
                }
            }
            // Where Archive moves mail, for a server that may mark no archive folder (IMAP,
            // JMAP). A chosen folder that left the server turns Archive off until another is chosen.
            SettingRow {
                id: archiveRow
                readonly property var facts: root.archiveFacts
                visible: root.accountKind.archivePicker
                title: qsTr("Archive folder")
                status: root.archiveRowData.status
                description: root.archiveRowData.descriptionKind === "gone"
                    ? qsTr("%1 is not on the server, so Archive is off. Choose another folder.").arg(root.archiveRowData.goneName)
                    : root.archiveRowData.descriptionKind === "none"
                    ? qsTr("Mailbox found no Archive folder, so Archive is off. Choose the folder Archive moves mail to.")
                    : qsTr("Archive moves mail to this folder. Automatic uses the archive folder that Mailbox finds on the server.")
                Select {
                    id: archiveSelect
                    objectName: "archiveFolderSelect"
                    Layout.preferredWidth: Theme.px(240)
                    label: qsTr("Archive folder")
                    hideLabel: true
                    enabled: root.archiveRowData.hasFacts
                    placeholder: qsTr("Loading…")
                    options: root.archiveOptions
                    value: root.archiveRowData.hasFacts ? root.archiveRowData.selectedId : undefined
                    onActivated: v => {
                        if (core.archiveChoiceChanged(JSON.stringify(root.archiveFacts ?? null), String(v)))
                            root.archiveFolderChosen(v)
                    }
                }
            }
        }
    }

    SettingGroup {
        title: qsTr("Sign-in")
        SettingCard {
            // IMAP. "Edit" (a new connection test) and "Change password" come with their flows;
            // until then the rows say where the account connects and where its password is.
            SettingRow {
                visible: root.signInData.imapServerVisible
                title: qsTr("Server")
                description: root.signInData.imapServerKind === "hosts"
                    ? qsTr("Incoming %1 · Outgoing %2").arg(root.signInData.mailHost).arg(root.signInData.sendHost)
                    : root.signInData.server
            }
            SettingRow {
                visible: root.signInData.imapPasswordVisible
                title: qsTr("Password")
                status: root.signInData.imapPasswordStatus
                description: root.signInData.imapPasswordDescriptionKind === "expired" ? qsTr("The server did not accept the saved password.")
                    : qsTr("Mailbox keeps it in your system keyring.")
            }
            // Proton Mail Bridge. "Change Bridge password" comes with its flow.
            SettingRow {
                visible: root.signInData.protonRowVisible
                title: qsTr("Proton Mail Bridge")
                description: qsTr("Mailbox keeps the Bridge password in your system keyring. Bridge must run on this computer.")
            }

            // Gmail.
            SettingRow {
                visible: root.signInData.googleRowVisible
                title: qsTr("Google account")
                status: root.signInData.googleStatus
                description: root.signInData.googleDescriptionKind === "expired" ? qsTr("Google ended the sign-in. Mail is paused until you sign in again.")
                    : qsTr("Signed in with Google.")
                Button {
                    id: signIn
                    // A message or the list end can ask for a new sign-in while the account still
                    // syncs, so the button always shows.
                    variant: root.signInExpired ? "primary" : "secondary"
                    icon.name: "google"
                    text: qsTr("Sign in again")
                    loading: root.signingIn
                    loadingLabel: qsTr("Signing in…")
                    onClicked: root.signInAgain()
                }
            }

            // Microsoft. One sign-in opens mail, sending and the calendar, so all of them pause;
            // an account added before the Graph calendar has none.
            SettingRow {
                id: microsoftSignInRow
                visible: root.signInData.microsoftRowVisible
                title: qsTr("Microsoft account")
                status: root.signInData.microsoftStatus
                description: root.signInData.microsoftDescriptionKind === "signedIn" ? qsTr("Signed in with Microsoft.")
                    : root.signInData.microsoftDescriptionKind === "expiredCalendar" ? qsTr("Microsoft ended the sign-in. Mail, sending and calendar are paused until you sign in again.")
                    : qsTr("Microsoft ended the sign-in. Mail and sending are paused until you sign in again.")
                Button {
                    id: microsoftSignIn
                    // A message or the list end can ask for a new sign-in while the account still
                    // syncs, so the button always shows.
                    variant: root.signInExpired ? "primary" : "secondary"
                    icon.name: "microsoft"
                    text: qsTr("Sign in again")
                    loading: root.signingIn
                    loadingLabel: qsTr("Signing in…")
                    onClicked: root.signInAgain()
                }
            }

            // Bridge has a new certificate (FixBridgeCert). The new certificate is trusted only
            // by a click; "Do not trust" keeps the block.
            SettingRow {
                visible: root.signInData.bridgeRowVisible
                title: qsTr("Bridge certificate")
                status: root.signInData.bridgeRowStatus
                description: root.signInData.bridgeDescriptionKind === "failed" ? qsTr("Mailbox now trusts the new certificate, but Bridge is not running.")
                    : root.signInData.bridgeDescriptionKind === "declined" ? qsTr("You did not trust the new certificate, so %1 stays paused. Trust it here when you know that Bridge made it.").arg(root.account.name)
                    : qsTr("Bridge has a new certificate, so Mailbox stopped. This is normal after you reinstall or reset Bridge. If you did neither, do not trust it.")

                HelpCard {
                    id: bridgeCard
                    readonly property var was: root.bridgeFacts?.was ?? null
                    readonly property var now: root.bridgeFacts?.now ?? null
                    readonly property bool launcher: root.bridgeFacts?.launcher ?? false
                    function when(c) {
                        return core.certificateWhenKind(c.validFrom ?? "") === "validFrom"
                            ? qsTr("valid from %1").arg(Format.certificateDate(c.validFrom))
                            : Format.fingerprint(c.fingerprint).split("\n")[0] + "…"
                    }
                    Layout.fillWidth: true
                    Layout.maximumWidth: 440
                    icon: root.bridgeCardData.icon
                    tone: root.bridgeCardData.tone
                    title: root.bridgeTitle(root.bridgeCardData.titleKind)
                    subtitle: root.bridgeSubtitle(root.bridgeCardData.subtitleKind)
                    text: root.bridgeText(root.bridgeCardData.textKind)
                    facts: root.bridgeFailed ? [] : [
                        was ? { label: qsTr("Was"), value: when(was), old: true } : null,
                        now ? { label: qsTr("Now"), value: when(now) + " · " + root.account.mailHost } : null
                    ].filter(f => f !== null)
                    details: root.bridgeFailed ? [] : [
                        was ? { label: qsTr("Was"), value: Format.fingerprint(was.fingerprint), mono: true, old: true } : null,
                        now ? { label: qsTr("Now"), value: Format.fingerprint(now.fingerprint), mono: true } : null
                    ].filter(f => f !== null)
                    // "Open Bridge" only when Bridge has a desktop entry here.
                    actions: {
                        const list = JSON.parse(core.bridgeActions(root.bridgeFailed, root.declined, launcher, now === null))
                        return list.map(action => root.bridgeActionObject(action))
                    }
                    busyAction: root.checking ? 0 : -1
                    onActionClicked: index => {
                        const plan = JSON.parse(core.bridgeAction(index, root.bridgeFailed, root.declined,
                            root.checking, launcher, now === null))
                        if (plan.kind === "openBridge") root.openBridge()
                        else if (plan.kind === "decline") {
                            root.declineCertificate()
                            // The focus stays in the card: on the trust that is still offered.
                            if (plan.focusFirst) Qt.callLater(() => bridgeCard.actionButton(0)?.forceActiveFocus(Qt.TabFocusReason))
                        } else if (plan.kind === "retry") {
                            root.fixStep = plan.setFixStep
                            root.retryBlocked()
                        } else if (plan.kind === "trust") {
                            root.fixStep = plan.setFixStep
                            root.trustCertificate(bridgeCard.now.fingerprint)
                        }
                    }
                }
            }

            // The fix, in a Sign-in row.
            SettingRow {
                visible: root.signInData.fixRowVisible
                title: qsTr("Sign-in")
                status: root.signInData.fixRowStatus
                description: root.signInData.fixRowDescriptionKind === "outlookWaiting" ? qsTr("Microsoft’s sign-in page is open in your browser. Sign in there, then come back here.")
                    : root.signInData.fixRowDescriptionKind === "outlook" ? qsTr("%1 signed you in but did not let Mailbox read mail. The usual cause: IMAP is off in Outlook settings.").arg(root.providerName)
                    : root.signInData.fixRowDescriptionKind === "fastmailCalendar" ? qsTr("Fastmail did not accept the app password. Mail, sending and calendar are paused.")
                    : root.signInData.fixRowDescriptionKind === "fastmail" ? qsTr("Fastmail did not accept the app password. Mail and sending are paused.")
                    : root.signInData.fixRowDescriptionKind === "adminCalendar" ? qsTr("Mailbox needs a new approval to read mail. The calendar still syncs.")
                    : qsTr("Mailbox needs a new approval to read mail.")

                HelpCard {
                    id: fixCard
                    readonly property bool refused: root.fixCardData.refused
                    readonly property bool waiting: root.fixCardData.waiting
                    readonly property bool passwordOpen: root.fixCardData.passwordOpen
                    Layout.fillWidth: true
                    Layout.maximumWidth: 440
                    icon: root.fixCardData.icon
                    tone: root.fixCardData.tone
                    title: root.fixTitle(root.fixCardData.titleKind)
                    subtitle: root.fixSubtitle(root.fixCardData.subtitleKind, root.checkedAt)
                    headAction: root.fixHeadAction(root.fixCardData.headActionKind)
                    text: root.fixText(root.fixCardData.textKind)
                    steps: root.fixSteps(core.fixStepsKind(root.fix))
                    // Depends only on the card's shape: a new list makes new buttons.
                    actions: root.fixActionObjects(JSON.parse(core.fixActions(root.fix, waiting, passwordOpen)))
                    busyAction: core.fixBusyAction(root.fix, root.checking, root.signingIn, waiting)
                    onHeadActionClicked: root.openUrl(root.fixCardData.headActionUrl)
                    onActionClicked: index => {
                        const plan = JSON.parse(core.fixAction(index, root.fix, root.fixStep, root.signInWaiting, root.checking))
                        if (plan.kind === "signInAgain") root.signInAgain()
                        else if (plan.kind === "openUrl") root.openUrl(root.signInUrl)
                        else if (plan.kind === "cancelSignIn") root.cancelSignIn()
                        else if (plan.kind === "defer") {
                            // Later: the new shape replaces the button that sends this signal.
                            if (plan.call === "openPassword") Qt.callLater(root.openPassword)
                            else Qt.callLater(root.closePassword)
                        } else if (plan.kind === "submitPassword") root.submitPassword()
                        else if (plan.kind === "retry") {
                            root.fixStep = plan.setFixStep
                            root.retryBlocked()
                        }
                    }

                    // FixAdminConsent: the approval page for the admin.
                    CopyField {
                        id: approvalLink
                        visible: root.fix === "adminConsent" && value !== ""
                        Layout.fillWidth: true
                        label: qsTr("Approval link for your admin")
                        value: core.approvalLink(JSON.stringify(root.blocked))
                        hint: qsTr("Mailbox asks to read and send your mail and to read and change your calendars. Nothing else.")
                    }
                    // FixFastmailPlan: a new app password, in the card (owner, 2026-11-19: no dialog).
                    TextField {
                        id: passwordField
                        visible: fixCard.passwordOpen
                        Layout.fillWidth: true
                        label: qsTr("App password")
                        echoMode: TextInput.Password
                        readOnly: root.checking
                        hint: qsTr("Paste a new app password from Fastmail, with access to Mail, Contacts & Calendars.")
                        error: root.passwordError(core.passwordErrorKind(root.fixStep))
                        onTextChanged: if (core.passwordEditResetsStep(root.fix, root.fixStep)) root.fixStep = "password"
                        Connections {
                            target: passwordField.input
                            function onAccepted() { root.submitPassword() }
                        }
                        Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Escape && !root.checking
                        Keys.onEscapePressed: root.closePassword()
                    }
                    // FixOutlookImap waiting: the browser has Microsoft's page.
                    RowLayout {
                        visible: fixCard.waiting
                        spacing: 10
                        Spinner {
                            size: 14
                            decorative: true
                        }
                        Label {
                            style: Theme.text.caption
                            color: Theme.fgMuted
                            text: qsTr("Waiting for Microsoft…")
                        }
                    }
                }
            }

            // ADR 0016 D4: only the paused services say so. Proton shows the row always: its calendar is
            // not shared with mail apps (AccountProvider proton).
            SettingRow {
                visible: root.servicesData.visible
                title: qsTr("Services")
                description: qsTr("What this account syncs.")
                ServiceList {
                    id: services
                    services: root.servicesData.items.map(s => root.serviceRow(s))
                }
            }
        }
    }

    // The account's own choice lives in Settings › Notifications.
    AccountSending {
        id: sending
        account: root.account
        providerName: root.providerName
        importing: root.importing
        onSenderNameSaved: name => root.senderNameSaved(name)
        onIdentitySaved: (address, name) => root.identitySaved(address, name)
        onIdentityRemoved: address => root.identityRemoved(address)
        onSignatureSwitchesSaved: (address, forReplies, aboveQuote) => root.signatureSwitchesSaved(address, forReplies, aboveQuote)
        onSignatureRemoved: address => root.signatureRemoved(address)
        onSignatureWindowRequested: (address, name) => root.signatureWindowRequested(address, name)
        onImportClicked: root.importClicked()
    }

    SettingGroup {
        title: qsTr("Notifications")
        SettingCard {
            SettingRow {
                objectName: "accountNotifications"
                title: qsTr("New mail")
                description: root.notifyText
                clickable: true
                onClicked: root.openNotifications()
            }
        }
    }

    SettingGroup {
        title: qsTr("Remove")
        SettingCard {
            SettingRow {
                title: qsTr("Remove from this computer")
                description: qsTr("The mail stays on the server.")
                Button {
                    id: remove
                    variant: "danger"
                    text: qsTr("Remove account")
                    onClicked: root.removeClicked()
                }
            }
        }
    }
}
