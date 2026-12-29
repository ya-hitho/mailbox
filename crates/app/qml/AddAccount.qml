import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import QtQuick.Templates as T
import Mailbox
import Mailbox.Ui

// Adding an account: first-run setup and "add account" (journey spec
// the guided setup for every provider).
// Artboard MailOnboard (Mailbox Screens): one page for the whole flow. The onboarding scene and
// its words stay; under them one 320 px slot holds the step (welcome, address, checking, password,
// wrong, manual, proton, confirm, calendar, waiting, syncing, done). The states with no board of
// their own keep the parts of SetupAddress, ImapLimits, SetupCalendar, SetupMicrosoft and
// SetupProton in that slot: what Mailbox found, the limits, the calendar on another host, the
// Bridge certificate, the browser sign-in that ended badly.
//
// The slot follows `step`, `busy` and `problem` (`view`). Google and Microsoft sign in in the
// browser with no lookup. "Other provider" finds the provider from the address (AccountSetup.find,
// ADR 0016 D8) and shows what it found in place: an app-password provider with its how-to and the
// password, a Google or Microsoft domain to sign in with, Proton Mail Bridge, servers to confirm,
// or no settings. Proton reads Bridge's certificate with no sign-in (AccountSetup.findBridge); the
// person trusts it, and the check and the saved account accept only that certificate.
// AccountSetup tests the servers, finds the CalDAV calendar (no pick step: every calendar found
// is connected) and saves the account; the Google and Microsoft paths call MailService.
// A step change cross-fades the words and the slot in place; the scene follows the step and
// never leaves. After the first account is saved, first-run setup holds the page: "Getting your
// mail" until its newest mail is in, then the done sequence and the hand-off to the inbox (`added`).
// Gmail (artboards GmailConnect and GmailConnectThemes): every Google entry (the chooser, a
// typed gmail.com address, a Google Workspace domain) opens the Gmail page with three paths: the
// Google sign-in, an app password, and the person's own Google app. Until Google ends its review
// of Mailbox, Google can refuse the sign-in; the next step is always on the page, and
// `refusedBy` hides a link or a Back to a path that already failed.
// Accounts from other mail apps (artboard MoveIn, docs/adr/0027): Migrate looks for the accounts
// of Thunderbird, Geary and the others on this computer each time the chooser shows. When it finds
// one that Mailbox can add, a card above the provider buttons offers them (importChoose: the
// person picks), then each one comes in through the steps above (importSignIn: the servers come
// from the other app, the person signs in again; an IMAP account whose servers need a check opens
// the server form first; Google and Microsoft sign in in the browser), and a summary ends the
// queue (importSummary). Skip moves on to the next account; an account that is already in
// Mailbox is skipped with its reason. Mailbox never reads the other app's passwords.
// The capture driver and the tests set the state properties directly.
Rectangle {
    id: root


    // The state snapshot and all business rules live in Mailbox's AddAccountCore
    // (`crates/app-core/src/add_account.rs`). QML keeps the visual tree, motion, timers, focus,
    // dialogs, localized copy, bridge calls and the QML property mutations the plans ask for.
    AddAccountCore { id: core }

    // First run needs an account. A person adding another can close the provider chooser.
    property bool firstRun: true
    // This flow started as first-run setup: it keeps its pages after the account is saved, when
    // `firstRun` turns false.
    property bool onboarding: false
    onFirstRunChanged: if (firstRun) onboarding = true
    // welcome | address | manual | limits | calendar | google | microsoft | microsoftConfirm |
    // gmail | gmailPassword | gmailHelp | ownApp | gmailCalendar | ownAppTesting | importChoose |
    // importSignIn | importSummary.
    property string step: "welcome"
    // "" | finding | imap | smtp | calendar | saving | keyring | cancelling (Google)
    property string busy: ""
    // What went wrong, or null. From the test: { kind, side, reason }; else { kind, text }.
    property var problem: null
    // The browser sign-in the person picked: google | microsoft, or "".
    property string profile: ""
    // AccountSetup's `found` answer (settings and profile), or null.
    property var found: null
    // The person said yes to servers that are not confirmed (ADR 0016 D8).
    property bool confirmed: false
    // A passed test: { settings, can_move, has_archive }.
    property var checked: null
    // The account is saved: "Connected" shows for min-spinner, then `added` (T7).
    property bool connected: false
    // The calendar step: AccountSetup's `calendarFound` answer that needs the person, or null.
    property var calendarProblem: null
    property string calendarUrl: ""
    property string calendarPassword: ""
    property var calendarRequest: null
    property var calendar: null
    property string checkStep: "address"
    property string mailStep: "address"
    property string googleUrl: ""
    // Opens a page in the browser; a test puts its own function here.
    property var openUrl: url => Qt.openUrlExternally(url)
    property var microsoftSignedIn: null
    property string browserIssuer: "google"
    property var googleError: null
    property bool googleBlocked: false
    property int blockedAfter: 60000
    property int returnAfter: 15000
    property bool blockDue: false
    property double browserSince: 0
    property bool showDetails: false
    property string googleFrom: "welcome"
    property string bridge: "looking"
    property var bridgeCertificate: null
    property int bridgeRetryAfter: 5000
    // Mailbox's own Google sign-in (off until Google's review of Mailbox ends).
    property bool googleSignIn: false
    property string gmailFrom: "welcome"
    readonly property string noRefusal: googleSignIn ? "none" : "limit"
    property string refusedBy: noRefusal
    property var lastRefusal: null
    property bool passwordTried: false
    property string clientFileUrl: ""
    property var clientFile: null
    property bool ownSteps: false
    property bool ownForCalendar: false
    property string ownProject: AccountSetup.googleProject
    property var savedAccount: null
    property string calendarSignIn: ""
    property string calendarSignInText: ""
    property double testingEnds: 0
    property int testingAccount: -1
    property var pendingAnswer: null
    property bool windowActive: Window.active
    // Brings the window to the front; Main gives its own (`bringToFront`), a test its own.
    property var raiseWindow: () => {
        const w = Window.window
        if (w) {
            w.raise()
            w.requestActivate()
        }
    }
    // Opens the file dialog for the client file; a test puts its own function here.
    property var chooseClientFile: () => clientDialog.open()
    // A focus that follows a key (Enter, Esc) shows its ring; one after a click does not.
    property bool keyArrival: false

    // The form. The ports follow the security until the person types one.
    property string address: ""
    property string password: ""
    property string user: ""
    property string imapHost: ""
    property int imapPort: 993
    property string imapSecurity: "tls"
    property string smtpHost: ""
    property int smtpPort: 465
    property string smtpSecurity: "tls"
    property bool sentCopy: true
    // The server form focuses the sending server when the problem is about it.
    property bool focusSmtp: false

    // ---- Accounts from other mail apps (artboard MoveIn, docs/adr/0027) ----
    property var mailApps: null
    property var importChecked: ({})
    property var importQueue: []
    property int importIndex: -1
    property var importResults: []
    readonly property bool importing: importIndex >= 0 && importIndex < importQueue.length
    readonly property var importAccount: importing ? importQueue[importIndex].account : null
    readonly property string importApp: importing ? importQueue[importIndex].app : ""
    readonly property string importKind: importAccount ? importAccount.kind : ""
    readonly property string importCheck: importAccount ? importAccount.check : ""
    readonly property var importSkipViews: ["importSignIn", "manual", "proton", "trust", "gmail", "gmailPassword", "gmailHelp", "ownApp", "browserError"]
    readonly property var importRows: JSON.parse(core.importRows(JSON.stringify(mailApps ?? [])))
    property bool fromApps: false
    // The found card unfolds on the chooser when the answer comes (0 to 1).
    property real importReveal: importOffered ? 1 : 0
    Behavior on importReveal {
        enabled: root.shownView === "welcome" && root.settled
        NumberAnimation {
            duration: Theme.duration.slow * Theme.motionScale
            easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.easing.standard
        }
    }
    readonly property string signedInAlreadyIn: qsTr("The account you signed in to is already in Mailbox.")

    // "Import a Mailbox file" on the first page (docs/adr/0030): FileImport over this page.
    property bool importingFile: false
    property var everySetting: () => "{}"
    property var openFileDialog: d => d.open()
    function fileIn(name) {
        if (handedOff) return
        handedOff = true
        added(name, [])
    }

    signal closed()
    signal added(string name, var calendars)

    // For the tests: the controls they click and read.
    readonly property Item googleButton: chooser.google
    readonly property Item microsoftButton: chooser.microsoft
    readonly property Item otherButton: chooser.other
    readonly property alias cancelButton: sceneCancel
    readonly property alias fileButton: fileButton
    readonly property alias fileImport: fileImport
    readonly property alias scenePage: scenePage
    readonly property Item sceneItem: sceneLoader.item
    readonly property Item sceneAppPasswordButton: blockedBanner.actionItem
    readonly property Item sceneTitle: sceneWords.titleItem
    readonly property Item sceneBody: sceneWords.bodyItem
    readonly property alias lookingSteps: lookingSteps
    readonly property alias foundCard: foundCard
    readonly property alias editButton: editButton
    readonly property alias settingsLink: settingsLink
    readonly property alias openAgainLink: openAgainLink
    readonly property alias gmailCard: gmailCard
    readonly property alias waysList: waysList
    readonly property alias quietLinks: quietLinks
    readonly property alias blockedBanner: blockedBanner
    readonly property alias waitSteps: waitSteps
    readonly property alias clientIdField: clientIdField
    readonly property alias appPasswordCard: appPasswordCard
    readonly property alias signInOffBanner: signInOffBanner
    readonly property alias noPasswordPageButton: noPasswordPageButton
    readonly property alias gmailHelpCard: gmailHelpCard
    readonly property alias ownAppCard: ownAppCard
    readonly property alias stepsToggle: stepsToggle
    readonly property alias clientFileField: clientFileField
    readonly property alias changeFileButton: changeFileButton
    readonly property alias clientFileOk: clientFileOk
    readonly property alias calendarSteps: calendarSteps
    readonly property alias secondaryButton: secondaryButton
    readonly property alias testingCard: testingCard
    readonly property alias addressField: addressField
    readonly property alias passwordField: passwordField
    readonly property alias imapHostField: imapHostField
    readonly property alias imapPortField: imapPortField
    readonly property alias imapSecurityField: imapSecurityField
    readonly property alias statusCard: statusCard
    readonly property alias problemBanner: problemBanner
    readonly property alias connectSteps: connectSteps
    readonly property alias backButton: backButton
    readonly property alias primaryButton: primaryButton
    readonly property alias googleBannerItem: googleBannerItem
    readonly property Item appPasswordButton: quietLinks.link("password")
    readonly property alias anotherAccountButton: anotherAccountButton
    readonly property alias detailsButton: detailsButton
    readonly property alias calendarUrlField: calendarUrlField
    readonly property alias calendarHelp: calendarHelp
    readonly property alias calendarFacts: calendarFacts
    readonly property alias calendarPasswordField: calendarPasswordField
    readonly property alias bridgeHelp: bridgeHelp
    readonly property alias bridgeSteps: bridgeSteps
    readonly property alias bridgePasswordField: bridgePasswordField
    readonly property alias bridgeCard: bridgeCard
    readonly property alias importCard: importCard
    readonly property alias importList: importList
    readonly property alias importFactsItem: importFactsItem
    readonly property alias importEditLink: importEditLink
    readonly property alias importSkipButton: importSkipButton
    readonly property alias importSummarySteps: importSummarySteps
    readonly property alias importCheckBanner: importCheckBanner

    // Islands: the page is one island on the chrome.
    readonly property bool islands: Theme.islands && width >= Theme.widthMedium
    color: islands ? Theme.navGround : Theme.canvas
    Rectangle {
        visible: root.islands
        anchors { fill: parent; margins: 6 }
        radius: Theme.radiusMd
        color: Theme.island
    }

    // ---- Localized copy (QML keeps qsTr; core selects the kind) ----
    readonly property string limitText: qsTr("Until Google ends its review of Mailbox, Google limits how many people can sign in to Mailbox, and that limit is full. An app\u00a0password still connects mail and sending.")
    readonly property var warnSteps: [
        [qsTr("On the warning page, select "), { strong: qsTr("Advanced") }, qsTr(", then "), { strong: qsTr("Go to Mailbox (unsafe)") }, "."],
        [qsTr("Check "), { strong: qsTr("Select all") }, qsTr(", then select "), { strong: qsTr("Continue") }, "."]
    ]
    readonly property var ownAppSteps: [
        [qsTr("Make a project, then turn on the "), { strong: qsTr("Gmail API") }, qsTr(" and the "), { strong: qsTr("Google Calendar API") }, "."],
        [qsTr("In "), { strong: qsTr("Google Auth Platform") }, qsTr(", select "), { strong: qsTr("Get\u00a0started") }, qsTr(": app name "), { strong: "Mailbox" }, qsTr(", your email address, Audience "), { strong: qsTr("External") }, "."],
        [qsTr("In "), { strong: qsTr("Clients") }, qsTr(", make a "), { strong: qsTr("Desktop\u00a0app") }, qsTr(" client and download its JSON file.")],
        [qsTr("In "), { strong: qsTr("Audience") }, qsTr(", select "), { strong: qsTr("Publish\u00a0app") }, qsTr(". In Testing, Google ends the sign-in every 7\u00a0days.")]
    ]
    readonly property var googlePages: ({
        appPasswords: "https://myaccount.google.com/apppasswords",
        twoStep: "https://myaccount.google.com/signinoptions/two-step-verification",
        cloud: "https://console.cloud.google.com/auth/overview",
        audience: "https://console.cloud.google.com/auth/audience"
    })
    readonly property var help: ({
        "": qsTr("Some providers need an app password. Your provider’s help pages say if yours does.")
    })
    readonly property var appPasswordErrors: ({
        fastmail: qsTr("Fastmail did not accept this app password. Your Fastmail password does not work here: make an app password in your Fastmail settings."),
        icloud: qsTr("Apple did not accept this app-specific password. Your Apple Account password does not work here: make an app-specific password in your Apple Account."),
        yahoo: qsTr("Yahoo did not accept this app password. Your Yahoo password does not work here: make an app password in your Yahoo account security settings.")
    })
    readonly property var appPasswordHints: ({
        fastmail: qsTr("Fastmail needs an app password for mail apps. Make one in your Fastmail settings."),
        icloud: qsTr("Apple needs an app-specific password for mail apps. Make one in your Apple Account."),
        yahoo: qsTr("Yahoo needs an app password for mail apps. Make one in your Yahoo account security settings.")
    })
    readonly property string keyringText: qsTr("Mailbox keeps your password in the system keyring, but no keyring is running. Start one, for example GNOME Keyring or KeePassXC.")
    readonly property var certificateReasons: ({
        unknown_issuer: qsTr("is not from a trusted authority (it may be self‑signed)"),
        expired: qsTr("has expired"),
        wrong_name: qsTr("is for a different server"),
        other: qsTr("is not valid")
    })
    readonly property string chooserBody: qsTr("Read Gmail, Outlook, iCloud and all your other mail in one fast inbox.")

    // ---- State snapshot and derived decisions ----
    function stateObject(includeShownView = true) {
        const state = {
            firstRun: firstRun, onboarding: onboarding, step: step, busy: busy, problem: problem,
            profile: profile, found: found, confirmed: confirmed, checked: checked,
            connected: connected, calendarProblem: calendarProblem, calendarUrl: calendarUrl,
            calendarPassword: calendarPassword, calendarRequest: calendarRequest, calendar: calendar,
            checkStep: checkStep, mailStep: mailStep, googleUrl: googleUrl,
            microsoftSignedIn: microsoftSignedIn, browserIssuer: browserIssuer,
            googleError: googleError, googleBlocked: googleBlocked, blockDue: blockDue,
            browserSince: browserSince, returnAfter: returnAfter, blockedAfter: blockedAfter,
            showDetails: showDetails, googleFrom: googleFrom,
            bridge: bridge, bridgeCertificate: bridgeCertificate, googleSignIn: googleSignIn,
            gmailFrom: gmailFrom, refusedBy: refusedBy, lastRefusal: lastRefusal,
            passwordTried: passwordTried, clientFileUrl: clientFileUrl, clientFile: clientFile,
            ownSteps: ownSteps, ownForCalendar: ownForCalendar, ownProject: ownProject,
            savedAccount: savedAccount, calendarSignIn: calendarSignIn,
            calendarSignInText: calendarSignInText, testingEnds: testingEnds,
            testingAccount: testingAccount,
            pendingAnswer: pendingAnswer !== null ? true : null,
            address: address, password: password, user: user, imapHost: imapHost,
            imapPort: imapPort, imapSecurity: imapSecurity, smtpHost: smtpHost,
            smtpPort: smtpPort, smtpSecurity: smtpSecurity, sentCopy: sentCopy,
            mailApps: mailApps, importChecked: importChecked, importQueue: importQueue,
            importIndex: importIndex, importResults: importResults, fromApps: fromApps,
            handedOff: handedOff, hold: hold, addedName: addedName, addedAddress: addedAddress,
            waitedEnough: waitedEnough, shownEnough: shownEnough, accountStates: accountStates,
            syncingJson: AccountSetup.syncing, lookingShown: lookingShown,
            lookingSince: lookingSince, focusSmtp: focusSmtp,
            addressValid: AccountSetup.isAddress(address), motionScale: Theme.motionScale
        }
        if (includeShownView) state.shownView = shownView
        return state
    }
    function currentStateJson() { return JSON.stringify(stateObject()) }
    readonly property string stateJson: JSON.stringify(stateObject(false))
    readonly property var d: JSON.parse(core.deriveWithShown(stateJson, shownView))

    readonly property bool hasDetails: d.hasDetails
    readonly property bool inBrowser: d.inBrowser
    readonly property string googleState: d.googleState
    readonly property bool googleRefusal: d.googleRefusal
    readonly property bool googleAddress: d.googleAddress
    readonly property bool workspace: d.workspace
    readonly property string appPasswordText: d.appPasswordText
    readonly property bool appPasswordValid: d.appPasswordValid
    readonly property string appPasswordHint: appPasswordHints[d.preset] ?? ""
    readonly property string preset: d.preset
    readonly property string domain: d.domain
    readonly property string providerName: d.providerName
    readonly property bool hasSettings: d.hasSettings
    readonly property bool unverified: d.unverified
    readonly property bool working: d.working
    readonly property string problemKind: d.problemKind
    readonly property bool sendingProblem: d.sendingProblem
    readonly property bool connecting: d.connecting
    readonly property bool wantsCalendar: d.wantsCalendar
    readonly property string calendarKind: d.calendarKind
    readonly property bool calendarAddressCard: d.calendarAddressCard
    readonly property string calendarHost: d.calendarHost
    readonly property string calendarStart: d.calendarStart
    readonly property string result: d.result
    readonly property bool wantsPassword: d.wantsPassword
    readonly property string jmapSession: d.jmapSession
    readonly property string jmapHost: d.jmapHost
    readonly property string mailHostShown: d.mailHostShown
    readonly property string sendHostShown: d.sendHostShown
    readonly property string checkingHost: d.checkingHost
    readonly property string view: d.view
    readonly property string viewKey: d.viewKey
    readonly property string sceneMode: d.sceneMode
    readonly property bool compactScene: d.compactScene
    readonly property bool formView: d.formView
    readonly property bool bannerView: d.bannerView
    readonly property bool keepOpen: d.keepOpen || !!(fileImport.item && fileImport.item.busy)
    readonly property bool locked: d.locked
    readonly property bool waitingForGoogle: d.waitingForGoogle
    readonly property bool primaryVisible: d.primaryVisible
    readonly property bool backVisible: d.backVisible
    readonly property bool backEnabled: d.backEnabled
    readonly property string backText: d.backTextKey === "skipCalendar" ? qsTr("Skip the calendar")
        : d.backTextKey === "cancel" ? qsTr("Cancel") : qsTr("Back")
    readonly property bool importOffered: d.importOffered
    readonly property var importAppNames: d.importAppNames
    readonly property var importAddresses: d.importAddresses
    readonly property int importCount: d.importCount
    readonly property int importDone: d.importDone
    readonly property var importSteps: (d.importSteps ?? []).map(row => ({
        state: row.state,
        label: row.label,
        meta: row.state === "done"
            ? (row.providerKind === "google" ? qsTr("Gmail") : row.providerKind === "microsoft" ? qsTr("Outlook") : qsTr("IMAP"))
            : qsTr("skipped"),
        detail: row.state === "info"
            ? (row.reasonKind === "signedInInstead" ? qsTr("You signed in to %1 instead.").arg(row.reasonArg)
                : row.reason !== "" ? row.reason : qsTr("Add it later in Settings › Accounts."))
            : ""
    }))
    readonly property var importFacts: [
        { label: qsTr("Incoming"), value: imapHost + " · " + securityName(imapSecurity) },
        { label: qsTr("Outgoing"), value: smtpHost + " · " + securityName(smtpSecurity) }
    ]
    readonly property var googleBanner: {
        if (!d.googleBanner) return null
        return {
            tone: d.googleBanner.tone,
            icon: d.googleBanner.icon,
            text: d.googleBanner.textKind === "limit" ? limitText : (googleError ? googleError.text : "")
        }
    }
    readonly property string gmailPasswordError: d.gmailPasswordErrorKind === "googleRejected"
        ? qsTr("Google did not accept this app password.")
        : d.gmailPasswordErrorKind === "googleShort"
            ? qsTr("App passwords have 16\u00a0letters. This one does not.") : ""
    readonly property string passwordError: {
        const kind = d.passwordErrorKind
        if (kind === "") return ""
        if (kind === "googleRejected") return qsTr("Google did not accept this app password.")
        if (kind === "googleShort") return qsTr("App passwords have 16\u00a0letters. This one does not.")
        if (kind === "fastmail") return appPasswordErrors.fastmail
        if (kind === "icloud") return appPasswordErrors.icloud
        if (kind === "yahoo") return appPasswordErrors.yahoo
        return qsTr("%1 did not accept this password. Check it, or make a new one.").arg(providerName)
    }
    readonly property var banner: {
        const b = d.banner
        if (!b) return null
        switch (b.kind) {
        case "connectSmtp":
            return { tone: "danger", icon: "alert", action: qsTr("Edit sending settings"),
                text: qsTr("Reading mail works, but sending does not: Mailbox cannot connect to %1 on port %2.").arg(b.host).arg(b.port) }
        case "connectImap":
            return { tone: "danger", icon: "alert", action: qsTr("Edit"),
                text: qsTr("Mailbox cannot connect to %1 on port %2. Check the port and security.").arg(b.host).arg(b.port) }
        case "passwordSmtp":
            return { tone: "danger", icon: "alert", action: qsTr("Edit sending settings"),
                text: qsTr("Reading mail works, but sending does not: %1 did not accept the password.").arg(b.host) }
        case "certificate":
            return { tone: "danger", icon: "shield-off", action: qsTr("Edit"),
                text: qsTr("The certificate of %1 %2. Mailbox connects only to servers it can verify. Check the server name.")
                    .arg(b.host).arg(certificateReasons[b.reasonKind] ?? certificateReasons.other) }
        case "offline":
            return { tone: "warning", icon: "wifi-off", action: "", text: qsTr("You are offline. Connect to the internet.") }
        case "keyring":
            return { tone: "danger", icon: "lock", action: "", text: keyringText }
        case "duplicate":
            return { tone: "", icon: "check", action: "", text: qsTr("%1 is already in Mailbox.").arg(b.address) }
        case "failed":
            return { tone: "danger", icon: "alert", action: "", text: qsTr("Mailbox could not save the account. Try again.") }
        default:
            return null
        }
    }
    readonly property string primaryLoadingText: {
        switch (d.primaryLoadingTextKey) {
        case "looking": return qsTr("Looking…")
        case "waiting": return qsTr("Waiting for Google…")
        case "working": return qsTr("Working…")
        default: return qsTr("Connecting…")
        }
    }
    readonly property string primaryText: {
        const p = d.primaryText
        switch (p.key) {
        case "connected": return qsTr("Connected")
        case "addOneAccount": return qsTr("Add 1 account")
        case "addAccounts": return qsTr("Add %1 accounts").arg(p.count)
        case "openInbox": return qsTr("Open the inbox")
        case "continueGoogle": return qsTr("Continue with Google")
        case "continueMicrosoft": return qsTr("Continue with Microsoft")
        case "tryAgain": return qsTr("Try again")
        case "continue": return qsTr("Continue")
        case "useHost": return qsTr("Use %1").arg(p.host)
        case "openTwoStep": return qsTr("Open 2\u2011Step Verification")
        case "chooseJson": return qsTr("Choose the JSON file…")
        case "chooseAnotherJson": return qsTr("Choose another JSON file…")
        case "signInCalendar": return qsTr("Sign in for the calendar")
        case "goToMail": return qsTr("Go to your mail")
        case "signInAgain": return qsTr("Sign in again")
        case "useAppPassword": return qsTr("Use an app password")
        case "adding": return qsTr("Adding…")
        case "addAccount": return qsTr("Add account")
        case "openIt": return qsTr("Open it")
        case "trustConnect": return qsTr("Trust and connect")
        case "setUpBridge": return qsTr("Set up Bridge")
        case "useBridge": return qsTr("Use Bridge on this computer")
        case "typeSettings": return qsTr("Type settings")
        case "useTheseServers": return qsTr("Use these servers")
        default: return qsTr("Connect")
        }
    }
    readonly property bool primaryLoading: d.primaryLoading
    readonly property string primaryIcon: d.primaryIcon
    readonly property bool primaryEnabled: d.primaryEnabled
    readonly property var foundInfo: {
        const fi = d.foundInfo
        if (!fi) return null
        const servers = () => [{ label: qsTr("Mail"), value: fi.mail }, { label: qsTr("Sending"), value: fi.sending }]
        switch (fi.kind) {
        case "provider":
            return { icon: "check", tone: "success", title: qsTr("%1 account found").arg(fi.providerName),
                subtitle: fi.known ? qsTr("From the known providers") : qsTr("%1 uses %2").arg(fi.domain).arg(fi.providerName),
                text: appPasswordHint, facts: [] }
        case "microsoft":
            return { icon: "microsoft", tone: "", title: qsTr("Microsoft account found"),
                subtitle: fi.known ? qsTr("From the known providers") : qsTr("%1 uses %2").arg(fi.domain).arg(fi.providerName),
                text: qsTr("Sign in with %1 in your browser. Mailbox gets mail, sending and calendar from one sign-in, and never sees your password.").arg("Microsoft"),
                facts: [] }
        case "protonKnown":
            return { icon: "check", tone: "success", title: qsTr("Proton account found"), subtitle: qsTr("From the known providers"),
                text: qsTr("Proton Mail works in Mailbox through Proton Mail Bridge, an app from Proton that runs on this computer. The next step shows how to set it up."),
                facts: [] }
        case "protonCustom":
            return { icon: "alert", tone: "warning", title: qsTr("Proton account found"),
                subtitle: qsTr("From the mail server records of %1").arg(fi.domain),
                text: qsTr("Proton Mail works in Mailbox through Proton Mail Bridge on this computer. Continue only if you use Bridge here: Mailbox sends your Bridge password to it."),
                facts: [{ label: qsTr("Mail"), value: qsTr("Proton Mail Bridge on this computer") }] }
        case "unverified":
            return { icon: "alert", tone: "warning", title: qsTr("Servers found, not confirmed"),
                subtitle: fi.fromProbe ? qsTr("Found by trying the usual server names of %1").arg(fi.domain)
                    : qsTr("From the mail server records of %1").arg(fi.domain),
                text: qsTr("%1 does not publish its settings. Use these servers only if they belong to your provider: Mailbox sends your password to them.").arg(fi.domain),
                facts: servers() }
        case "settings":
            return { icon: "check", tone: "success", title: qsTr("Settings found"),
                subtitle: qsTr("Published by %1").arg(fi.domain), text: "", facts: servers() }
        case "notFound":
            return { icon: "info", tone: "", title: qsTr("No settings found"), subtitle: fi.domain,
                text: qsTr("Mailbox did not find the servers for this address. Type them yourself: the help pages of your provider show them. Also check the address for a spelling error."),
                facts: [] }
        default:
            return null
        }
    }
    readonly property string calendarTitle: d.calendarTitleKey === "otherHost" ? qsTr("Your calendar is on another server")
        : d.calendarTitleKey === "password" ? qsTr("This password is for mail only")
        : qsTr("No calendar found")
    readonly property string calendarBody: d.calendarBodyKey === "otherHost"
        ? qsTr("%1 says its calendars are on another server. Mailbox sends your password there only if you say yes.").arg(d.domain)
        : d.calendarBodyKey === "password"
            ? qsTr("%1 did not let this app password open your calendars. Mail keeps working with it.").arg(providerName)
            : qsTr("Mailbox could not find a calendar for %1. If your provider has one, paste its calendar address. Your provider’s help pages list it, often as the CalDAV address.").arg(d.domain)
    readonly property var bridgeFacts: [
        { label: qsTr("Address"), value: imapHost },
        { label: qsTr("Valid from"), value: bridgeCertificate ? Format.certificateDate(bridgeCertificate.valid_from) : "" }
    ].filter(f => f.value !== "")
    readonly property var bridgeDetails: bridgeCertificate
        ? [{ label: "SHA-256", value: Format.fingerprint(bridgeCertificate.fingerprint), mono: true }] : []
    readonly property string bridgePasswordError: d.bridgePasswordErrorKind === "bridgeRejected"
        ? qsTr("Bridge did not accept this password. In Bridge, open Mailbox details and copy it again.") : ""
    readonly property var shownLinks: (d.shownLinks ?? []).map(key => ({
        key: key,
        label: key === "password" ? qsTr("Use an app password")
            : key === "ownapp" ? qsTr("Use your own Google app") : qsTr("Use the Google sign-in")
    }))
    readonly property string settingsText: d.settingsText
        ? qsTr("Open %1 settings").arg(d.settingsText.providerName) : ""
    readonly property string browserBody: browserIssuer === "microsoft"
        ? qsTr("Sign in to Microsoft, then come back.") : qsTr("Sign in to Google, then come back.")
    readonly property string testingDate: testingEnds > 0
        ? Qt.formatDate(new Date(testingEnds), "d MMMM").replace(" ", "\u00a0") : ""
    readonly property var words: {
        const w = d.words
        switch (w.key) {
        case "welcomeFirst": return [qsTr("Add your first account"), chooserBody]
        case "welcomeOther": return [qsTr("Add another account"), chooserBody]
        case "waiting": return [qsTr("Continue in your browser"), browserBody]
        case "googleRefused": return [qsTr("Google did not let Mailbox sign in"), qsTr("Nothing was added to Mailbox.")]
        case "googleDenied": return [qsTr("Google did not give Mailbox access"), qsTr("Nothing was added to Mailbox.")]
        case "googlePartial": return [qsTr("Mailbox needs access to mail"), w.address !== "" ? w.address : qsTr("Nothing was added to Mailbox.")]
        case "gmail":
            return [qsTr("Sign in with Google"), w.from !== "address" ? qsTr("One sign-in in your browser gives mail and calendar.")
                : w.workspace ? qsTr("%1 uses Google Workspace.").arg(w.domain)
                : qsTr("Sign in as %1 in your browser.").arg(w.address)]
        case "gmailPassword": return [qsTr("Sign in with an app password"), qsTr("App passwords need 2\u2011Step Verification.")]
        case "gmailHelp": return [qsTr("Google shows no App passwords page"), w.address]
        case "ownApp": return [qsTr("Use your own Google app"), qsTr("Google’s limit for apps in review does not matter for an app with one user. Google still shows its warning once.")]
        case "gmailCalendarOffer": return [qsTr("Add your calendar?"), qsTr("%1 is connected.").arg(w.address)]
        case "gmailCalendarConnected": return [qsTr("Gmail is connected"), w.address]
        case "ownAppTesting": return [qsTr("Your Google app is in Testing"), qsTr("Google ends the sign-in of %1 on %2.").arg(w.name).arg(testingDate)]
        case "address": return [qsTr("Your email address"), qsTr("Mailbox finds the settings of your provider.")]
        case "looking": return [qsTr("Looking for your provider"), w.address]
        case "found": return [foundInfo ? foundInfo.title : "", w.address]
        case "password": return [qsTr("Sign in to %1").arg(w.providerName), w.address]
        case "checking": return [qsTr("Connecting to %1").arg(w.providerName), w.address]
        case "manualCheck": return [qsTr("Server settings"), qsTr("Check the settings for %1. Your provider’s help pages list them.").arg(w.domain)]
        case "manualNone": return [qsTr("Server settings"), qsTr("Mailbox found no settings for %1. Your provider’s help pages list them.").arg(w.domain)]
        case "proton": return [qsTr("Add Proton Mail"), qsTr("Proton encrypts your mail, so mail apps read it through Proton Mail Bridge, an app from Proton on this computer.")]
        case "trust": return [qsTr("Trust the Bridge certificate"), qsTr("Bridge makes its own certificate, so no authority can vouch for it. Mailbox trusts it for Bridge on this computer only, and stops if it ever changes.")]
        case "limits": return [qsTr("Almost ready"), qsTr("The connection works. One thing to know first.")]
        case "confirm": return [qsTr("Add this account?"), qsTr("Microsoft signed you in as %1.").arg(w.address)]
        case "calendar": return [calendarTitle, calendarBody]
        case "syncing": return [qsTr("Getting your mail"), qsTr("Your newest mail comes first.")]
        case "done": return [qsTr("Your inbox is ready"), qsTr("%1 is on this computer.").arg(w.address)]
        case "importChoose": return [qsTr("Add your accounts"), w.appNames.length === 1
            ? qsTr("From %1 on this computer.").arg(w.appNames[0]) : qsTr("From the mail apps on this computer.")]
        case "importSignIn": return [qsTr("Sign in to %1").arg(w.address),
            qsTr("Account %1 of %2 from %3").arg(w.index).arg(w.total).arg(w.app)]
        case "importSummary": return [qsTr("Your accounts are here"), w.done === 1
            ? qsTr("1 account came in. Its mail syncs from the server.")
            : qsTr("%1 accounts came in. Their mail syncs from the server.").arg(w.done)]
        default: return ["", ""]
        }
    }

    // ---- Plan application ----
    function applyUpdates(u) {
        if (!u) return
        if (u.resetPorts === true) {
            imapPortField.typed = false
            smtpPortField.typed = false
        }
        if ("step" in u) root.step = u.step
        if ("busy" in u) root.busy = u.busy
        if ("problem" in u) root.problem = u.problem
        if ("profile" in u) root.profile = u.profile
        if ("found" in u) root.found = u.found
        if ("confirmed" in u) root.confirmed = u.confirmed
        if ("checked" in u) root.checked = u.checked
        if ("connected" in u) root.connected = u.connected
        if ("calendarProblem" in u) root.calendarProblem = u.calendarProblem
        if ("calendarUrl" in u) root.calendarUrl = u.calendarUrl
        if ("calendarPassword" in u) root.calendarPassword = u.calendarPassword
        if ("calendarRequest" in u) root.calendarRequest = u.calendarRequest
        if ("calendar" in u) root.calendar = u.calendar
        if ("checkStep" in u) root.checkStep = u.checkStep
        if ("mailStep" in u) root.mailStep = u.mailStep
        if ("googleUrl" in u) root.googleUrl = u.googleUrl
        if ("microsoftSignedIn" in u) root.microsoftSignedIn = u.microsoftSignedIn
        if ("browserIssuer" in u) root.browserIssuer = u.browserIssuer
        if ("googleError" in u) {
            const e = u.googleError
            root.googleError = e && e.textKey === "keyringText"
                ? { state: e.state, text: root.keyringText, details: e.details ?? "" } : e
        }
        if ("googleBlocked" in u) root.googleBlocked = u.googleBlocked
        if ("blockDue" in u) root.blockDue = u.blockDue
        if ("browserSince" in u) root.browserSince = u.browserSince
        if ("showDetails" in u) root.showDetails = u.showDetails
        if ("googleFrom" in u) root.googleFrom = u.googleFrom
        if ("gmailFrom" in u) root.gmailFrom = u.gmailFrom
        if ("bridge" in u) root.bridge = u.bridge
        if ("bridgeCertificate" in u) root.bridgeCertificate = u.bridgeCertificate
        if ("refusedBy" in u) root.refusedBy = u.refusedBy
        if ("lastRefusal" in u) root.lastRefusal = u.lastRefusal
        if ("passwordTried" in u) root.passwordTried = u.passwordTried
        if ("clientFileUrl" in u) root.clientFileUrl = u.clientFileUrl
        if ("clientFile" in u) root.clientFile = u.clientFile
        if ("ownSteps" in u) root.ownSteps = u.ownSteps
        if ("ownForCalendar" in u) root.ownForCalendar = u.ownForCalendar
        if ("savedAccount" in u) root.savedAccount = u.savedAccount
        if ("calendarSignIn" in u) root.calendarSignIn = u.calendarSignIn
        if ("calendarSignInText" in u) root.calendarSignInText = u.calendarSignInText
        if ("testingEnds" in u) root.testingEnds = u.testingEnds
        if ("testingAccount" in u) root.testingAccount = u.testingAccount
        if ("address" in u) root.address = u.address
        if ("password" in u) root.password = u.password
        if ("user" in u) root.user = u.user
        if ("imapHost" in u) root.imapHost = u.imapHost
        if ("imapSecurity" in u) root.imapSecurity = u.imapSecurity
        if ("imapPort" in u) root.imapPort = u.imapPort
        if ("smtpHost" in u) root.smtpHost = u.smtpHost
        if ("smtpSecurity" in u) root.smtpSecurity = u.smtpSecurity
        if ("smtpPort" in u) root.smtpPort = u.smtpPort
        if ("sentCopy" in u) root.sentCopy = u.sentCopy
        if ("importChecked" in u) root.importChecked = u.importChecked
        if ("importQueue" in u) root.importQueue = u.importQueue
        if ("importIndex" in u) root.importIndex = u.importIndex
        if ("importResults" in u) root.importResults = materializeResults(u.importResults)
        if ("handedOff" in u) root.handedOff = u.handedOff
        if ("hold" in u) root.hold = u.hold
        if ("addedName" in u) root.addedName = u.addedName
        if ("addedAddress" in u) root.addedAddress = u.addedAddress
        if ("waitedEnough" in u) root.waitedEnough = u.waitedEnough
        if ("shownEnough" in u) root.shownEnough = u.shownEnough
        if ("focusSmtp" in u) root.focusSmtp = u.focusSmtp
    }
    function materializeResults(rows) {
        return (rows ?? []).map(r => {
            if (r && r.reasonKind === "signedInInstead")
                return Object.assign({}, r, { reason: qsTr("You signed in to %1 instead.").arg(r.reasonArg) })
            return r
        })
    }
    function applyPlan(plan) {
        if (!plan) return
        applyUpdates(plan.updates)
        for (const action of (plan.actions ?? [])) runAction(action)
    }
    function runAction(a) {
        switch (a.kind) {
        case "none": break
        case "added": added(a.name, a.calendars ?? []); break
        case "closed": closed(); break
        case "accountIn": accountIn(a.name, a.calendars ?? [], a.address); break
        case "importNext": importNext(a.result); break
        case "skipImport": skipImport(a.reasonKind === "signedInAlreadyIn" ? signedInAlreadyIn : (a.reason ?? "")); break
        case "startImport": startImport(); break
        case "openInbox": openInbox(); break
        case "setUpBridge": setUpBridge(); break
        case "findBridge": findBridge(); break
        case "save": save(); break
        case "afterCheck": afterCheck(); break
        case "connect": connect(); break
        case "find": find(); break
        case "edit": edit(); break
        case "connectAppPassword": connectAppPassword(); break
        case "finishGmail": finishGmail(); break
        case "addCalendar": addCalendar(); break
        case "signInAgain": signInAgain(); break
        case "useAppPassword": useAppPassword(); break
        case "useOwnApp": useOwnApp(); break
        case "useClientFile": useClientFile(); break
        case "continueWithGoogle": continueWithGoogle(); break
        case "continueWithMicrosoft": continueWithMicrosoft(); break
        case "startBrowserSignIn": startBrowserSignIn(a.issuer); break
        case "openGmail": openGmail(a.from); break
        case "openUrl": openUrl(a.url); break
        case "openUrlKey": openUrl(googlePages[a.key]); break
        case "chooseClientFile": chooseClientFile(); break
        case "forget": forget(); break
        case "focusAddress": addressField.input.forceActiveFocus(); break
        case "focusStepLater": Qt.callLater(focusStep); break
        case "findCalendar": findCalendar(a.url, a.own); break
        case "skipCalendar": skipCalendar(); break
        case "accountSetupFind": AccountSetup.find(a.address); break
        case "accountSetupCheck": AccountSetup.check(a.request, a.password); break
        case "accountSetupSave": AccountSetup.save(a.request, a.password, a.calendarPassword); break
        case "accountSetupFindCalendar": AccountSetup.findCalendar(a.request, a.password); break
        case "accountSetupFindBridge": AccountSetup.findBridge(a.settings); break
        case "accountSetupCheckKeyring": AccountSetup.checkKeyring(); break
        case "accountSetupCancel": AccountSetup.cancel(); break
        case "accountSetupCancelGoogleCalendar": AccountSetup.cancelGoogleCalendar(); break
        case "accountSetupRefresh": AccountSetup.refresh(); break
        case "accountSetupAddGoogleCalendar": AccountSetup.addGoogleCalendar(a.account); break
        case "accountSetupReadGoogleClient": AccountSetup.readGoogleClient(a.file); break
        case "accountSetupSaveGoogleClient": AccountSetup.saveGoogleClient(a.file); break
        case "mailServiceCancelSignIn": MailService.cancelSignIn(); break
        case "mailServiceDiscardMicrosoftSignIn": MailService.discardMicrosoftSignIn(); break
        case "mailServiceConfirmMicrosoftAccount": MailService.confirmMicrosoftAccount(); break
        case "mailServiceAddGmailAccount": MailService.addGmailAccount(a.hint); break
        case "mailServiceAddMicrosoftAccount": MailService.addMicrosoftAccount(a.hint); break
        case "mailServiceReconnectAccount": MailService.reconnectAccount(a.account); break
        case "restartConnectedHold": connectedHold.restart(); break
        case "stopConnectedHold": connectedHold.stop(); break
        case "restartSyncCap": syncCap.restart(); break
        case "restartSyncMin": syncMin.restart(); break
        case "stopLookingHold": lookingHold.stop(); break
        case "holdFirstSync": holdFirstSync(a.name, a.address); break
        case "toInbox": toInbox(); break
        case "handOff": handOff(); break
        case "settleSync": settleSync(); break
        case "finishOwnApp": finishOwnApp(a.name); break
        case "accountInHold": holdFirstSync(a.name, a.address); break
        }
    }

    // ---- Actions (thin wrappers; core plans the transition) ----
    function pick(key) { applyPlan(JSON.parse(core.pick(currentStateJson(), key))) }
    function back() { applyPlan(JSON.parse(core.back(currentStateJson()))) }
    function primary() { applyPlan(JSON.parse(core.primary(currentStateJson()))) }
    function find() { applyPlan(JSON.parse(core.find(currentStateJson()))) }
    function applyFound(answer) {
        applyPlan(JSON.parse(core.applyFound(currentStateJson(), JSON.stringify(answer ?? null))))
    }
    function fill(answer) {
        applyUpdates(JSON.parse(core.fillFields(JSON.stringify(answer ?? null))))
        imapPortField.typed = false
        smtpPortField.typed = false
    }
    function settings() { return JSON.parse(core.settings(currentStateJson())) }
    function sentPassword() { return core.sentPassword(currentStateJson()) }
    function checkRequest() { return JSON.parse(core.checkRequest(currentStateJson())) }
    function saveRequest() { return JSON.parse(core.saveRequest(currentStateJson())) }
    function setUpBridge() {
        bridgeMissingTold = false
        applyPlan(JSON.parse(core.setUpBridge(currentStateJson())))
    }
    function findBridge() { applyPlan(JSON.parse(core.findBridge(currentStateJson()))) }
    function connect() { applyPlan(JSON.parse(core.connect(currentStateJson()))) }
    function save() { applyPlan(JSON.parse(core.save(currentStateJson()))) }
    function afterCheck() { applyPlan(JSON.parse(core.afterCheck(currentStateJson()))) }
    function findCalendar(url, own) {
        applyPlan(JSON.parse(core.findCalendar(currentStateJson(), url === null || url === undefined ? "" : JSON.stringify(url), !!own)))
    }
    function skipCalendar() { applyPlan(JSON.parse(core.skipCalendar(currentStateJson()))) }
    function edit() { applyPlan(JSON.parse(core.edit(currentStateJson()))) }
    function continueWithGoogle() { startBrowserSignIn("google") }
    function continueWithMicrosoft() { startBrowserSignIn("microsoft") }
    function startBrowserSignIn(issuer) { applyPlan(JSON.parse(core.startBrowser(currentStateJson(), issuer))) }
    function useAnotherAccount() { applyPlan(JSON.parse(core.useAnotherAccount(currentStateJson()))) }
    function openGmail(from) { applyPlan(JSON.parse(core.openGmail(currentStateJson(), from))) }
    function backFromGmail() { applyPlan(JSON.parse(core.back(currentStateJson()))) }
    function leaveForPath() { applyPlan(JSON.parse(core.leaveForPath(currentStateJson()))) }
    function useAppPassword() { applyPlan(JSON.parse(core.useAppPassword(currentStateJson()))) }
    function useOwnApp() { applyPlan(JSON.parse(core.useOwnApp(currentStateJson()))) }
    function backFromPath() { applyPlan(JSON.parse(core.backFromPath(currentStateJson()))) }
    function connectAppPassword() { applyPlan(JSON.parse(core.connectAppPassword(currentStateJson()))) }
    function finishGmail() { applyPlan(JSON.parse(core.finishGmail(currentStateJson()))) }
    function addCalendar() { applyPlan(JSON.parse(core.addCalendar(currentStateJson()))) }
    function readClientFile(url) { applyPlan(JSON.parse(core.readClientFile(currentStateJson(), url))) }
    function useClientFile() { applyPlan(JSON.parse(core.useClientFile(currentStateJson()))) }
    function signInAgain() { applyPlan(JSON.parse(core.signInAgain(currentStateJson()))) }
    function accountIn(name, calendars, address) {
        applyPlan(JSON.parse(core.accountIn(currentStateJson(), name ?? "", JSON.stringify(calendars ?? []), address ?? "")))
    }
    function handOff() { applyPlan(JSON.parse(core.handOff(currentStateJson()))) }
    function holdFirstSync(name, address) {
        applyPlan(JSON.parse(core.holdFirstSync(currentStateJson(), name ?? "", address ?? "")))
    }
    function toInbox() { applyPlan(JSON.parse(core.toInbox(currentStateJson()))) }
    function settleSync() { applyPlan(JSON.parse(core.settleSync(currentStateJson()))) }
    function chooseImports() {
        applyPlan(JSON.parse(core.chooseImports(JSON.stringify(mailApps ?? []))))
    }
    function toggleImport(key) {
        const r = JSON.parse(core.toggleImport(JSON.stringify(mailApps ?? []), JSON.stringify(importChecked), key))
        if (r.changed) importChecked = r.checked
    }
    function startImport() { applyPlan(JSON.parse(core.startImport(currentStateJson()))) }
    function importNext(result) {
        const resultJson = result === null || result === undefined ? "null" : JSON.stringify(result)
        let kept = ""
        const request = core.importKeepRequest(currentStateJson(), resultJson)
        if (request !== "") {
            const r = JSON.parse(request)
            kept = Migrate.keepNames(r.address, r.label, r.name)
        }
        applyPlan(JSON.parse(core.importNext(currentStateJson(), resultJson, kept ?? "")))
    }
    function skipImport(reason) { applyPlan(JSON.parse(core.skipImport(currentStateJson(), reason ?? ""))) }
    function endImport() { applyPlan(JSON.parse(core.endImport(currentStateJson()))) }
    function openInbox() { applyPlan(JSON.parse(core.openInbox(currentStateJson()))) }
    function googleAnswered(state, text, details) {
        applyPlan(JSON.parse(core.googleAnswered(currentStateJson(), state ?? "", text ?? "", details ?? "")))
    }
    function finishOwnApp(name) { accountIn(name, [], name) }
    function forget() { applyPlan(JSON.parse(core.forget())) }
    function securityName(security) { return core.securityName(security) }
    function canImport(account) { return core.canImport(JSON.stringify(account ?? null)) }
    function sameAddress(a, b) { return core.sameAddress(a ?? "", b ?? "") }
    function helpPage(name) { return found ? core.helpPage(JSON.stringify(found), name) : "" }
    function serverFact(s) {
        return s.host + " · " + s.port + " · " + (s.security === "tls" ? "TLS" : "STARTTLS")
    }
    function problemHost() { return sendingProblem ? smtpHost : imapHost }
    function problemPort() { return sendingProblem ? smtpPort : imapPort }
    function whenActive(answer) {
        raiseWindow()
        if (windowActive) answer()
        else pendingAnswer = answer
    }
    onWindowActiveChanged: {
        if (!windowActive) return
        if (pendingAnswer) {
            const answer = pendingAnswer
            pendingAnswer = null
            answer()
        }
        applyPlan(JSON.parse(core.windowActive(currentStateJson(), Date.now())))
    }
    Timer {
        running: root.waitingForGoogle
        interval: root.blockedAfter
        onTriggered: {
            root.blockDue = true
            if (root.windowActive) root.googleBlocked = true
        }
    }

    // T7: "Connected" holds for min-spinner, then the dialog closes into the app.
    property string addedName: ""
    Timer {
        id: connectedHold
        interval: Theme.timing.minSpinner
        onTriggered: root.accountIn(root.addedName, root.calendar ? root.calendar.calendars : [], root.address.trim())
    }

    // ---- First-run: the first sync and done ----
    // syncing (the newest mail comes in) | done (the success sequence) | "": no hold.
    property string hold: ""
    property string addedAddress: ""
    property int syncWaitMax: 15000
    property int syncShowMin: 1000
    // Each account's sync state ({ name, state }) while the page holds; a test sets its own.
    property var accountStates: hold === "" ? [] : JSON.parse(MailService.accountStatesJson)
    readonly property var heldState: accountStates.find(a => a.name === addedName) ?? null
    readonly property var heldProgress: hold === "" ? null
        : JSON.parse(AccountSetup.syncing).find(a => a.name === addedName) ?? null
    onHeldStateChanged: settleSync()
    onHeldProgressChanged: settleSync()
    property bool waitedEnough: false
    property bool shownEnough: false
    Timer { id: syncCap; interval: root.syncWaitMax; onTriggered: { root.waitedEnough = true; root.settleSync() } }
    Timer { id: syncMin; interval: root.syncShowMin; onTriggered: { root.shownEnough = true; root.settleSync() } }
    // Once: the page goes on showing while Main fades it out.
    property bool handedOff: false
    // 0-1700 ms: the scene's done sequence (the words rise at 600 ms). 1900 ms: the column fades
    // out (ease-exit); 2000 ms: the inbox takes the window (artboard CalendarOnboard's timings).
    SequentialAnimation {
        running: root.hold === "done" && Theme.motionScale > 0
        PauseAnimation { duration: 1900 * Theme.motionScale }
        ScriptAction { script: scenePage.leave() }
        PauseAnimation { duration: 100 * Theme.motionScale }
        ScriptAction { script: root.toInbox() }
    }

    // ---- Bridge and window answers (thin handlers) ----
    Connections {
        target: AccountSetup
        function onFound(json) {
            const answer = JSON.parse(json)
            const arrival = JSON.parse(core.foundArrival(root.currentStateJson(), Date.now(), Theme.timing.minSpinner))
            if (!arrival.apply) {
                root.pendingFound = answer
                lookingHold.interval = arrival.delay
                lookingHold.restart()
                return
            }
            root.applyFound(answer)
        }
        function onStage(side) { root.busy = side }
        function onBridgeFound(json) {
            root.applyPlan(JSON.parse(core.bridgeFound(root.currentStateJson(), json)))
        }
        function onChecked(json) {
            root.applyPlan(JSON.parse(core.checked(root.currentStateJson(), json)))
        }
        function onCalendarFound(json) {
            root.applyPlan(JSON.parse(core.calendarFound(root.currentStateJson(), json)))
        }
        function onSaved(json) {
            root.applyPlan(JSON.parse(core.saved(root.currentStateJson(), json)))
        }
        function onKeyringChecked(ready) {
            root.applyPlan(JSON.parse(core.keyringChecked(root.currentStateJson(), ready)))
        }
    }
    Connections {
        target: AccountSetup
        function onGoogleClientRead(json) {
            const plan = JSON.parse(core.googleClientRead(root.currentStateJson(), json))
            if (!plan.apply) return
            root.whenActive(() => {
                root.applyUpdates(plan.updates)
                Qt.callLater(root.focusStep)
            })
        }
        function onGoogleClientSaved(json) {
            root.applyPlan(JSON.parse(core.googleClientSaved(root.currentStateJson(), json)))
        }
        function onCalendarSignIn(state, text, url) {
            const plan = JSON.parse(core.calendarSignIn(root.currentStateJson(), state ?? "", text ?? "", url ?? ""))
            if (!plan.apply) return
            if (plan.browser) {
                root.openUrl(plan.url)
                return
            }
            root.whenActive(() => {
                root.applyUpdates(plan.updates)
                Qt.callLater(root.focusStep)
            })
        }
    }
    Connections {
        target: MailService
        function onGoogleSignIn(account, state, text, url, details) {
            if (account !== (root.googleFrom === "ownAppTesting" ? root.testingAccount : -1) || root.step !== "google") return
            if (state === "browser") {
                root.googleUrl = url
                root.browserSince = Date.now()
                root.openUrl(url)
                return
            }
            if (state === "waiting") return
            root.busy = ""
            if (state === "cancelled" || state === "replaced") {
                root.step = root.googleFrom
                return
            }
            root.whenActive(() => root.googleAnswered(state, text, details))
        }
        function onMicrosoftSignIn(account, state, json) {
            root.applyPlan(JSON.parse(core.microsoftSignIn(root.currentStateJson(), account, state ?? "", json ?? "")))
        }
    }
    onAddressChanged: if (step === "address" && !working) forget()
    onLockedChanged: if (locked) forceActiveFocus()
    onImapSecurityChanged: if (!imapPortField.typed) imapPort = core.portForSecurity("imap", imapSecurity)
    onSmtpSecurityChanged: if (!smtpPortField.typed) smtpPort = core.portForSecurity("smtp", smtpSecurity)
    // Each step shows with focus on its first field, or on its primary action; a refused
    // password is selected.
    function focusStep() {
        const f = JSON.parse(core.derive(currentStateJson())).focusTarget
        if (f.target === "none") return
        const reason = keyArrival ? Qt.TabFocusReason : Qt.OtherFocusReason
        switch (f.target) {
        case "googleButton": root.googleButton.forceActiveFocus(); break
        case "sceneCancel": sceneCancel.forceActiveFocus(reason); break
        case "primary":
            if (root.shownView === "ownApp" && stepsToggle.activeFocus) break
            primaryButton.forceActiveFocus(reason)
            break
        case "browserErrorPrimary":
            (primaryButton.visible ? primaryButton : backButton).forceActiveFocus(reason)
            break
        case "gmailPassword":
        case "password":
            passwordField.input.forceActiveFocus()
            if (f.select) passwordField.input.selectAll()
            break
        case "address": addressField.input.forceActiveFocus(); break
        case "importListFirst": importList.focusFirst(reason); break
        case "imapHost":
        case "smtpHost":
            if (!imapHostField.input.activeFocus && !smtpHostField.input.activeFocus)
                (f.target === "smtpHost" ? smtpHostField : imapHostField).input.forceActiveFocus()
            focusSmtp = false
            break
        case "bridgePassword":
            bridgePasswordField.input.forceActiveFocus()
            if (f.select) bridgePasswordField.input.selectAll()
            break
        case "protonLooking":
            (backButton.visible ? backButton : importSkipButton).forceActiveFocus()
            break
        case "calendarPassword": calendarPasswordField.input.forceActiveFocus(); break
        case "calendarUrl": calendarUrlField.input.forceActiveFocus(); break
        }
    }
    Connections {
        target: Migrate
        function onScanned(json) { root.mailApps = JSON.parse(json) }
    }
    Component.onCompleted: {
        Migrate.scan()
        onboarding = firstRun
        resizing.start()
        show()
    }
    Keys.onEscapePressed: if (step !== "calendar") {
        keyArrival = true
        back()
    }
    Keys.onReturnPressed: enter()
    Keys.onEnterPressed: enter()
    function enter() {
        const focus = Window.activeFocusItem
        const ownEnter = !!(focus && focus.ownEnter)
        const action = core.enter(step, ownEnter)
        if (action === "ignore") return
        keyArrival = true
        if (action === "ownEnter") { focus.clicked(); return }
        primary()
    }
    // T4: the checks show only after delay-spinner (a known domain answers before it), then for
    // at least min-spinner.
    property bool lookingShown: false
    property double lookingSince: 0
    property var pendingFound: null
    Timer {
        running: root.busy === "finding" && !root.lookingShown
        interval: Theme.timing.delaySpinner
        onTriggered: {
            root.lookingSince = Date.now()
            root.lookingShown = true
        }
    }
    Timer {
        id: lookingHold
        onTriggered: root.applyFound(root.pendingFound)
    }
    onBusyChanged: if (busy !== "finding") lookingShown = false
    // SetupProton notRunning: Mailbox looks for Bridge again every few seconds.
    Timer {
        running: root.step === "proton" && root.bridge === "notRunning" && !root.working
        interval: root.bridgeRetryAfter
        repeat: true
        onTriggered: root.findBridge()
    }
    onStepChanged: if (step === "welcome") Migrate.scan()

    // ---- Parts ----
    // The status line of a passed test with a limit (ImapLimits; .hb-sync as a row).
    component StatusCard: T.Control {
        id: status
        property string title
        property string detail

        implicitWidth: Math.round(implicitContentWidth + leftPadding + rightPadding)
        implicitHeight: Math.round(implicitContentHeight + topPadding + bottomPadding)
        topPadding: 12
        bottomPadding: 12
        leftPadding: 14
        rightPadding: 14
        Accessible.role: Accessible.StatusBar
        Accessible.name: title

        background: Surface {
            level: Theme.shadow.card
            radius: Theme.radiusLg
            color: Theme.surfaceCard
        }
        contentItem: RowLayout {
            spacing: 10
            Icon { name: "check"; size: 16; color: Theme.fgMuted }
            ColumnLayout {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                spacing: 2
                Label {
                    Layout.fillWidth: true
                    style: Theme.text.labelSm
                    elide: Text.ElideRight
                    text: status.title
                }
                Label {
                    Layout.fillWidth: true
                    style: Theme.text.caption
                    color: Theme.fgMuted
                    elide: Text.ElideRight
                    text: status.detail
                }
            }
        }
    }

    // What is on show: the last view until the fade-out ends, then the new one. The words keep
    // up with their view while no fade runs.
    property string shownView: ""
    property string shownKey: ""
    property var shownWords: ["", ""]
    // The view on show is the current one and no fade runs.
    readonly property bool settled: shownKey === viewKey && !scenePage.stepFading
    // The found card keeps its last words while it fades out.
    property var shownFound: null
    onFoundInfoChanged: if (foundInfo) shownFound = foundInfo
    onViewKeyChanged: if (shownKey !== "") scenePage.changeStep()
    onWordsChanged: if (!scenePage.stepFading && view === shownView) shownWords = words
    // A refused password in the view on show: its field again, the password selected.
    onProblemKindChanged: if (problemKind === "password" && settled) Qt.callLater(focusStep)
    function show() {
        shownView = view
        shownKey = viewKey
        shownWords = words
        scenePage.contentY = 0
        Qt.callLater(() => {
            focusStep()
            keyArrival = false
        })
    }

    // A tall step (server settings, Proton Mail Bridge) makes the scene compact, so the column fits.
    property real sceneSize: compactScene ? 120 : 200
    Behavior on sceneSize {
        NumberAnimation {
            duration: Theme.duration.slow * Theme.motionScale
            easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.easing.standard
        }
    }

    // The chooser's column sits a little above the middle of the free space: 2 parts above, 3
    // below, as CSS flex shares it. Every later step keeps that top, so the scene never moves.
    property real restHeight: 0
    // The chooser's height, with the found card at its end size while it unfolds.
    function keepRest() {
        if (shownView !== "welcome" || scenePage.stepFading) return
        restHeight = scenePage.column.implicitHeight
            + ((importOffered ? 1 : 0) - importReveal) * (importCard.implicitHeight + 12)
    }
    Timer { id: chooseImportsTimer; interval: 0; onTriggered: root.chooseImports() }
    onImportOfferedChanged: {
        keepRest()
        if (fromApps && importOffered && step === "welcome") chooseImportsTimer.restart()
    }
    // The column's height with the scene at its target size.
    readonly property real settledHeight: scenePage.column.implicitHeight
        - Math.round(sceneSize * 182 / 160) + Math.round((compactScene ? 120 : 200) * 182 / 160)
    readonly property real columnTop: {
        const rest = 0.4 * (scenePage.height - (restHeight > 0 ? restHeight : settledHeight))
        // The own app's guide grows down in place ("Show all steps"): the page scrolls instead.
        if (shownView === "ownApp") return Math.max(Theme.space6, rest)
        return Math.max(Theme.space6, Math.min(rest, scenePage.height - 2 * Theme.space6 - settledHeight))
    }
    property real columnY: columnTop
    Behavior on columnY {
        enabled: !resizing.running
        NumberAnimation {
            duration: Theme.duration.slow * Theme.motionScale
            easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.easing.standard
        }
    }
    Timer { id: resizing; interval: 100 }

    // A problem on the chooser (the keyring).
    readonly property var sceneBanner: shownView === "welcome" ? banner : null
    // A field that gets focus, or a banner that appears, scrolls into view in a short window.
    readonly property Item focusItem: Window.activeFocusItem
    onFocusItemChanged: Qt.callLater(ensureVisible, focusItem)
    onBannerChanged: Qt.callLater(() => ensureVisible(problemBanner))
    function ensureVisible(item) {
        if (!item || item === root || !item.visible || scenePage.contentHeight <= scenePage.height) return
        const top = item.mapToItem(scenePage.contentItem, 0, 0).y
        const bottom = top + item.height
        if (top < scenePage.contentY + 24)
            scenePage.contentY = Math.max(0, top - 24)
        else if (bottom > scenePage.contentY + scenePage.height - 24)
            scenePage.contentY = Math.min(scenePage.contentHeight - scenePage.height, bottom + 24 - scenePage.height)
    }

    // The client file Google Cloud gives. The portal has the focus while it is open.
    FileDialog {
        id: clientDialog
        title: qsTr("Choose the JSON file of your Google app")
        nameFilters: [qsTr("Google client file (*.json)")]
        onAccepted: root.readClientFile(String(selectedFile))
    }

    Loader {
        id: fileImport
        z: 1
        anchors.fill: parent
        active: root.importingFile
        sourceComponent: FileImport {
            firstRun: true
            settings: root.everySetting
            openDialog: root.openFileDialog
            onClosed: {
                root.importingFile = false
                // An import that did not finish can have brought the first account.
                AccountSetup.refresh()
                root.forceActiveFocus()
            }
            onFinished: name => root.fileIn(name)
        }
    }

    OnboardPage {
        id: scenePage
        anchors.fill: parent
        visible: !fileImport.item?.shown
        columnTop: root.columnY
        // The import's list is wider than the column (.ob-form--wide).
        columnWidth: root.shownView === "importChoose" ? 440 : 380
        step: stepColumn
        onStepSwapped: root.show()
        onHeightChanged: resizing.restart()
        Connections {
            target: scenePage.column
            function onImplicitHeightChanged() { root.keepRest() }
        }

        Loader {
            id: sceneLoader
            Layout.alignment: Qt.AlignHCenter
            Layout.preferredWidth: root.sceneSize
            Layout.preferredHeight: Math.round(root.sceneSize * 182 / 160)
            sourceComponent: OnboardScene {
                kind: "mail"
                size: root.sceneSize
                ground: root.islands ? Theme.island : Theme.canvas
                mode: root.sceneMode
            }
        }

        ColumnLayout {
            id: stepColumn
            Layout.fillWidth: true
            spacing: 0

            OnboardWords {
                id: sceneWords
                title: root.shownWords[0]
                body: root.shownWords[1]
                rising: root.hold === "done"
            }

            // The chooser (welcome) and the browser sign-in (waiting).
            Banner {
                visible: root.sceneBanner !== null
                Layout.fillWidth: true
                Layout.topMargin: 24
                tone: root.sceneBanner ? root.sceneBanner.tone : ""
                icon: root.sceneBanner ? root.sceneBanner.icon : "alert"
                text: root.sceneBanner ? root.sceneBanner.text : ""
            }
            // Accounts found in other mail apps (artboard MoveIn found): the card unfolds above
            // the buttons, 24 px under the words and 16 px over the buttons. With no card the
            // chooser is as before.
            Item {
                id: importCardBox
                visible: root.shownView === "welcome" && root.importReveal > 0
                Layout.alignment: Qt.AlignHCenter
                Layout.fillWidth: false
                Layout.preferredWidth: 320
                Layout.preferredHeight: 28 + Math.round(root.importReveal * (importCard.implicitHeight + 12))
                clip: root.importReveal < 1
                HelpCard {
                    id: importCard
                    anchors { left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: 16 }
                    opacity: root.importReveal
                    icon: "download"
                    title: root.importAppNames.length === 1 ? qsTr("Found %1").arg(root.importAppNames[0])
                        : qsTr("Found %1 mail apps").arg(root.importAppNames.length)
                    subtitle: root.importAddresses.length === 1 ? qsTr("1 account you can add")
                        : qsTr("%1 accounts you can add").arg(root.importAddresses.length)
                    headAction: qsTr("Add them")
                    headIcon: ""
                    onHeadActionClicked: if (!root.working) root.chooseImports()
                }
            }
            ProviderButtons {
                id: chooser
                visible: root.shownView === "welcome"
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: importCardBox.visible ? 0 : 28
                Layout.fillWidth: false
                Layout.preferredWidth: 300
                working: root.working
                googleSignIn: root.googleSignIn
                onPicked: key => root.pick(key)
            }
            // MoveIn welcome-file: a quiet way in for a Mailbox from another computer.
            Button {
                id: fileButton
                visible: root.shownView === "welcome" && root.firstRun
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: 12
                variant: "ghost"
                icon.name: "download"
                enabled: !root.working
                text: qsTr("Import a Mailbox file")
                onClicked: root.importingFile = true
            }
            // Google's warning steps, as a reminder while the person is on Google's pages.
            HelpCard {
                id: waitSteps
                visible: root.shownView === "waiting" && root.browserIssuer === "google"
                Layout.alignment: Qt.AlignHCenter
                Layout.fillWidth: false
                Layout.preferredWidth: 320
                Layout.topMargin: 24
                steps: root.warnSteps
            }
            RowLayout {
                visible: root.shownView === "waiting" || (root.shownView === "welcome" && !root.firstRun)
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: 24
                spacing: 8
                Button {
                    id: sceneCancel
                    size: "lg"
                    text: qsTr("Cancel")
                    enabled: root.busy !== "cancelling"
                    onClicked: root.back()
                }
            }
            // The browser sign-in waits: its page again, for a browser that was closed.
            Button {
                id: openAgainLink
                visible: root.shownView === "waiting"
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: 4
                variant: "ghost"
                size: "sm"
                icon.name: "external"
                enabled: root.googleUrl !== ""
                text: qsTr("Open the browser again")
                onClicked: root.openUrl(root.googleUrl)
            }
            // No answer yet: Google may show "Access blocked". It grows in under the Cancel row,
            // so Cancel and its focus never move.
            Banner {
                id: blockedBanner
                visible: root.shownView === "waiting" && root.browserIssuer === "google"
                shown: root.googleBlocked
                Layout.alignment: Qt.AlignHCenter
                Layout.fillWidth: false
                Layout.preferredWidth: 320
                Layout.topMargin: 24
                stacked: true
                icon: "info"
                text: qsTr("If Google shows “Access blocked”, Google does not let Mailbox sign in to this account.")
                action: qsTr("Use an app password")
                onActionClicked: root.useAppPassword()
            }

            // The slot (.ob-form): every other step, 320 px wide. In order: the checks,
            // the help card, facts, the server grid, the fields, then the actions.
            ColumnLayout {
                id: slot
                visible: root.formView
                Layout.alignment: Qt.AlignHCenter
                Layout.fillWidth: false
                // The import's list is wide (.ob-form--wide).
                Layout.preferredWidth: root.shownView === "importChoose" ? 440 : 320
                Layout.topMargin: 24
                spacing: 14

                // MoveIn choose: the accounts of each app, then what Mailbox reads.
                ImportList {
                    id: importList
                    visible: root.shownView === "importChoose"
                    Layout.fillWidth: true
                    apps: root.mailApps ?? []
                    checked: root.importChecked
                    onToggled: key => root.toggleImport(key)
                }
                Label {
                    visible: root.shownView === "importChoose"
                    Layout.fillWidth: true
                    style: Theme.text.caption
                    color: Theme.fgMuted
                    wrapMode: Text.WordWrap
                    text: qsTr("Mailbox reads only the account settings, never your passwords: you sign in again. Your mail comes from the server.")
                }
                // MoveIn summary: each account that came in, and each one skipped.
                SetupSteps {
                    id: importSummarySteps
                    visible: root.shownView === "importSummary"
                    Layout.fillWidth: true
                    steps: root.importSteps
                }

                // SetupAddress looking: the checks, after delay-spinner (T4).
                SetupSteps {
                    id: lookingSteps
                    visible: root.shownView === "looking"
                    Layout.fillWidth: true
                    steps: [
                        { state: "done", label: qsTr("Known providers"), meta: qsTr("no match") },
                        { state: "run", label: qsTr("Mail server records of %1…").arg(root.domain) },
                        { state: "wait", label: qsTr("Settings published by %1").arg(root.domain) }
                    ]
                }
                // Connecting and done: each check ends when its server answers (T7).
                SetupSteps {
                    id: connectSteps
                    visible: root.shownView === "checking"
                    Layout.fillWidth: true
                    steps: {
                        const checking = root.busy === "imap" || root.busy === "smtp"
                        const list = [
                            { state: root.busy === "imap" ? "run" : "done", label: qsTr("Mail"), meta: root.mailHostShown },
                            { state: root.busy === "imap" ? "wait" : root.busy === "smtp" ? "run" : "done", label: qsTr("Sending"), meta: root.sendHostShown }
                        ]
                        if (root.wantsCalendar) {
                            const count = root.calendar ? root.calendar.calendars.length : 0
                            list.push({
                                state: root.calendar ? "done" : checking ? "wait" : "run", label: qsTr("Calendar"),
                                meta: root.calendar ? (count === 1 ? qsTr("1 calendar") : qsTr("%1 calendars").arg(count))
                                    : root.busy === "calendar" ? root.calendarStart : ""
                            })
                        }
                        return list
                    }
                }
                // SetupProton looking and notRunning: Mailbox looks for Bridge again
                // every few seconds.
                SetupSteps {
                    id: bridgeSteps
                    visible: root.shownView === "proton" && root.bridge !== "password"
                    Layout.fillWidth: true
                    steps: root.bridge === "notRunning"
                        ? [{ state: "warn", label: qsTr("Bridge is not running on this computer"),
                             detail: qsTr("Open Bridge, then click Try again. Mailbox also checks again every few seconds.") }]
                        : [{ state: "run", label: qsTr("Looking for Bridge on this computer…") }]
                }
                // SetupCalendar checking: the typed calendar address.
                SetupSteps {
                    visible: root.shownView === "calendar" && root.calendarAddressCard && root.busy === "calendar"
                    Layout.fillWidth: true
                    steps: [{ state: "run", label: qsTr("Checking %1…").arg(root.checkingHost) }]
                }
                // ImapLimits: connected, with a limit to know about (F14).
                StatusCard {
                    id: statusCard
                    visible: root.shownView === "limits"
                    Layout.fillWidth: true
                    title: qsTr("Connected to %1").arg(root.domain)
                    detail: root.jmapHost !== "" ? root.jmapHost + " · JMAP" : root.imapHost + " · " + root.smtpHost
                }

                // The Gmail page: Google's warning, or the person's own Google app.
                HelpCard {
                    id: gmailCard
                    visible: root.shownView === "gmail"
                    Layout.fillWidth: true
                    icon: root.ownProject !== "" ? "check" : "info"
                    tone: root.ownProject !== "" ? "success" : ""
                    title: root.ownProject !== "" ? qsTr("Uses your own Google app") : qsTr("Google shows a warning first")
                    subtitle: root.ownProject !== "" ? root.ownProject : qsTr("Its review of Mailbox is not finished.")
                    text: root.ownProject !== "" ? qsTr("Google shows its warning again for this account.") : ""
                    steps: root.ownProject !== "" ? root.warnSteps : []
                }

                // G2 and G4: how the browser sign-in ended, and the next step.
                Banner {
                    id: googleBannerItem
                    visible: root.shownView === "browserError"
                    Layout.fillWidth: true
                    tone: root.googleBanner ? root.googleBanner.tone : ""
                    icon: root.googleBanner ? root.googleBanner.icon : "info"
                    text: root.googleBanner ? root.googleBanner.text : ""
                }
                // A Workspace admin can trust Mailbox by its client ID (public in every sign-in
                // link).
                CopyField {
                    id: clientIdField
                    visible: root.shownView === "browserError" && root.googleState === "refusedAdmin" && value !== ""
                    Layout.fillWidth: true
                    label: qsTr("Mailbox client ID")
                    value: root.googleState === "refusedAdmin" ? root.googleError.details : ""
                    action: qsTr("Copy")
                    elide: Text.ElideMiddle
                    hint: qsTr("The admin can mark Mailbox as Trusted with this ID in the Google Admin console, under Security › Access and data control › API controls.")
                }
                RowLayout {
                    visible: root.shownView === "browserError" && root.hasDetails && root.googleState !== "refusedAdmin"
                    Layout.topMargin: -6
                    spacing: 8
                    Button {
                        id: detailsButton
                        visible: root.hasDetails
                        variant: "ghost"
                        size: "sm"
                        text: root.showDetails ? qsTr("Hide details") : qsTr("Details")
                        onClicked: root.showDetails = !root.showDetails
                    }
                }
                Label {
                    visible: root.shownView === "browserError" && root.showDetails && root.hasDetails
                    Layout.fillWidth: true
                    style: Theme.text.caption
                    color: Theme.fgMuted
                    wrapMode: Text.WordWrap
                    text: root.googleError ? root.googleError.details : ""
                }

                // Google shows no App passwords page: 2-Step Verification, or the Workspace admin.
                HelpCard {
                    id: gmailHelpCard
                    visible: root.shownView === "gmailHelp"
                    Layout.fillWidth: true
                    icon: "alert"
                    tone: "warning"
                    title: root.workspace ? qsTr("Check with the admin") : qsTr("Check 2\u2011Step Verification")
                    subtitle: root.workspace ? qsTr("%1 uses Google Workspace").arg(root.domain) : ""
                    text: root.workspace
                        ? qsTr("Google shows the App passwords page only when 2\u2011Step Verification is on and the admin allows app passwords. Turn on 2\u2011Step Verification, or ask the admin to allow app passwords.")
                        : qsTr("Google shows the App passwords page only when 2\u2011Step Verification uses a code or a phone prompt. With security keys only, %1. With\u00a0Advanced Protection, Google lets only verified apps use Gmail, so Mailbox cannot connect yet.")
                            .arg(root.refusedBy === "limit" ? qsTr("use your own Google app") : qsTr("use the Google sign-in"))
                }

                // Your own Google app: how to make it; after a good file, only the step a file
                // cannot prove. The card's height eases to its new content.
                Item {
                    id: ownAppCardBox
                    visible: root.shownView === "ownApp"
                    Layout.fillWidth: true
                    implicitHeight: ownAppCard.implicitHeight
                    clip: ownAppCardHeight.running
                    Behavior on implicitHeight {
                        enabled: root.settled
                        NumberAnimation {
                            id: ownAppCardHeight
                            duration: Theme.duration.base * Theme.motionScale
                            easing.type: Easing.BezierSpline
                            easing.bezierCurve: Theme.easing.standard
                        }
                    }
                    HelpCard {
                        id: ownAppCard
                        width: parent.width
                        readonly property bool collapsed: root.clientFile !== null && !root.ownSteps
                        title: qsTr("Make the app")
                        headAction: qsTr("Open Google Cloud")
                        steps: collapsed ? [] : root.ownAppSteps
                        // A file proves steps 1 to 3; a wrong file names the step it is about.
                        textFormat: Text.RichText
                        text: !collapsed ? "" : rich(root.clientFile.ok
                            ? [qsTr("Last step: in "), { strong: qsTr("Audience") }, qsTr(", select "), { strong: qsTr("Publish\u00a0app") }, qsTr(". In Testing, Google ends the sign-in every 7\u00a0days.")]
                            : [qsTr("Step 3: in "), { strong: qsTr("Clients") }, qsTr(", make a "), { strong: qsTr("Desktop\u00a0app") }, qsTr(" client and download its JSON file.")])
                        onHeadActionClicked: root.openUrl(root.googlePages.cloud)
                        StepsAction {
                            id: stepsToggle
                            visible: root.clientFile !== null
                            text: root.ownSteps ? qsTr("Hide steps") : qsTr("Show all steps")
                            icon.name: "chevron-down"
                            iconRotation: root.ownSteps ? 180 : 0
                            Accessible.description: root.ownSteps ? qsTr("expanded") : qsTr("collapsed")
                            onClicked: root.ownSteps = !root.ownSteps
                        }
                    }
                }
                // The client file: its name cut in the middle, and Change.
                TextField {
                    id: clientFileField
                    visible: root.shownView === "ownApp" && root.clientFile !== null
                    Layout.fillWidth: true
                    label: qsTr("Client file (JSON)")
                    icon: "file"
                    readOnly: true
                    error: root.clientFile === null || root.clientFile.ok ? ""
                        : root.clientFile.kind === "web" ? qsTr("This client is a Web application. In Google Cloud, make a client of the type Desktop\u00a0app.")
                        : root.clientFile.kind === "unreadable" ? qsTr("Mailbox could not read this file. Choose it again.")
                        : qsTr("Mailbox found no Google client in this file. Download the JSON file of a Desktop\u00a0app client.")
                    text: fileName.elidedText
                    trailing: Button {
                        id: changeFileButton
                        visible: root.clientFile !== null && root.clientFile.ok
                        variant: "ghost"
                        size: "sm"
                        text: qsTr("Change")
                        onClicked: root.chooseClientFile()
                    }
                    TextMetrics {
                        id: fileName
                        font: clientFileField.input.font
                        elide: Text.ElideMiddle
                        elideWidth: Math.max(0, clientFileField.input.width)
                        text: root.clientFile ? root.clientFile.file : ""
                    }
                }
                RowLayout {
                    id: clientFileOk
                    visible: root.shownView === "ownApp" && root.clientFile !== null && root.clientFile.ok
                    Layout.topMargin: -8
                    spacing: 6
                    Icon { name: "check"; size: 12; color: Theme.success }
                    Label {
                        Layout.fillWidth: true
                        style: Theme.text.caption
                        color: Theme.fgMuted
                        elide: Text.ElideRight
                        text: qsTr("Desktop app client · %1").arg(root.clientFile ? root.clientFile.project : "")
                    }
                }

                // After an app password connects: mail and sending, and the calendar that needs
                // the Google sign-in.
                SetupSteps {
                    id: calendarSteps
                    visible: root.shownView === "gmailCalendar"
                    Layout.fillWidth: true
                    steps: [
                        { state: "done", label: qsTr("Mail"), meta: root.mailHostShown },
                        { state: "done", label: qsTr("Sending"), meta: root.sendHostShown },
                        root.calendarSignIn === "connected" ? { state: "done", label: qsTr("Calendar"), meta: qsTr("Google Calendar") }
                        : root.calendarSignIn === "waiting" ? { state: "run", label: qsTr("Calendar") }
                        : root.calendarSignIn === "failed" ? { state: "warn", label: qsTr("Calendar"), detail: root.calendarSignInText }
                        : { state: "info", label: qsTr("Calendar"), detail: root.refusedBy === "none"
                            ? qsTr("An app\u00a0password gives no access to Google Calendar. The Google sign-in does. Google shows a warning first, because its review of Mailbox is not finished.")
                            : root.googleSignIn ? qsTr("Google does not let Mailbox sign in to the calendar now. Add the calendar later in the account settings.")
                            : qsTr("The calendar needs the Google sign-in. It opens when Google ends its review of Mailbox.") }
                    ]
                }

                // Your own Google app in Testing: Google ends its sign-in after 7 days.
                HelpCard {
                    id: testingCard
                    visible: root.shownView === "ownAppTesting"
                    Layout.fillWidth: true
                    icon: "clock"
                    tone: "warning"
                    title: qsTr("Publish the app")
                    headAction: qsTr("Open Google Cloud")
                    steps: [[qsTr("In "), { strong: qsTr("Audience") }, qsTr(", select "), { strong: qsTr("Publish\u00a0app") }, "."],
                            [qsTr("Come back and select "), { strong: qsTr("Sign in again") }, qsTr(". Google does not end that sign-in after 7\u00a0days.")]]
                    onHeadActionClicked: root.openUrl(root.googlePages.audience)
                }

                // SetupAddress: what Mailbox found, and what to do next (T5). The
                // password of an app-password provider needs no card: its field says how.
                HelpCard {
                    id: foundCard
                    visible: root.shownView === "found"
                        || (root.shownView === "password" && root.result !== "provider")
                    Layout.fillWidth: true
                    icon: root.shownFound ? root.shownFound.icon : ""
                    tone: root.shownFound ? root.shownFound.tone : ""
                    title: root.shownFound ? root.shownFound.subtitle : ""
                    text: root.shownFound ? root.shownFound.text : ""
                    facts: root.shownFound ? root.shownFound.facts : []
                }
                // SetupProton: how to set up Bridge.
                HelpCard {
                    id: bridgeHelp
                    visible: root.shownView === "proton"
                    Layout.fillWidth: true
                    title: qsTr("Set up Bridge first")
                    headAction: qsTr("Get Bridge")
                    steps: [qsTr("Install and open Proton Mail Bridge."),
                            qsTr("Sign in to Proton in Bridge."),
                            qsTr("Copy the password that Bridge shows for this address.")]
                    onHeadActionClicked: root.openUrl(root.helpPage("app_password"))
                }
                // SetupProton trust: the certificate, its fingerprint under Details.
                HelpCard {
                    id: bridgeCard
                    visible: root.shownView === "trust"
                    Layout.fillWidth: true
                    title: qsTr("Proton Mail Bridge")
                    facts: root.bridgeFacts
                    details: root.bridgeDetails
                }
                // SetupCalendar password: how to make the calendar's own password.
                HelpCard {
                    id: calendarHelp
                    visible: root.shownView === "calendar" && root.calendarKind === "password" && root.preset === "fastmail"
                    Layout.fillWidth: true
                    title: qsTr("Make a calendar password")
                    headAction: qsTr("Open Fastmail")
                    steps: [[qsTr("In Fastmail, open "), { path: qsTr("Settings › Privacy & Security › App passwords") }, "."],
                            [qsTr("Make a new app password with "), { strong: qsTr("Calendars") }, qsTr(" or "), { strong: qsTr("Mail, Contacts & Calendars") }, "."],
                            qsTr("Paste it below.")]
                    onHeadActionClicked: root.openUrl(root.helpPage("app_password"))
                }
                // SetupCalendar otherHost: what the person says yes to.
                Facts {
                    id: calendarFacts
                    visible: root.shownView === "calendar" && root.calendarKind === "other_host"
                    facts: [{ label: qsTr("You typed"), value: root.domain }, { label: qsTr("Calendars"), value: qsTr("%1 · TLS").arg(root.calendarHost) }]
                }
                // MoveIn signin: the servers from the other app.
                Facts {
                    id: importFactsItem
                    visible: root.shownView === "importSignIn" && root.importKind === "imap"
                    facts: root.importFacts
                }
                // Server settings of an imported account that needs a check: why.
                Banner {
                    id: importCheckBanner
                    visible: root.shownView === "manual" && root.importing && root.importCheck !== ""
                    Layout.fillWidth: true
                    tone: "warning"
                    icon: root.importCheck === "security" ? "lock" : "alert"
                    text: root.importCheck === "security"
                        ? qsTr("%1 connects to this account with no encryption. Mailbox always encrypts: check the security with your provider.").arg(root.importApp)
                        : qsTr("%1 has no complete server settings for this account. Fill in the missing values.").arg(root.importApp)
                }

                // ImapCustom: each server with its port (92 px) and its security, then the
                // user name.
                GridLayout {
                    visible: root.shownView === "manual"
                    Layout.fillWidth: true
                    columns: 2
                    columnSpacing: 12
                    rowSpacing: 14
                    TextField {
                        id: imapHostField
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignTop
                        label: qsTr("Incoming server (IMAP)")
                        readOnly: root.working || root.connected
                        error: root.problemKind === "not_found" && !root.sendingProblem
                            ? qsTr("Mailbox cannot find %1. Check the server name.").arg(root.imapHost) : ""
                        text: root.imapHost
                        onTextChanged: root.imapHost = text
                    }
                    PortField {
                        id: imapPortField
                        readOnly: root.working || root.connected
                        port: root.imapPort
                        onEdited: value => root.imapPort = value
                    }
                    Segmented {
                        id: imapSecurityField
                        Layout.columnSpan: 2
                        Layout.topMargin: -6
                        label: qsTr("Incoming server security")
                        enabled: !root.working && !root.connected
                        options: [{ value: "tls", label: "TLS" }, { value: "starttls", label: "STARTTLS" }]
                        value: root.imapSecurity
                        onActivated: v => root.imapSecurity = v
                    }
                    TextField {
                        id: smtpHostField
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignTop
                        label: qsTr("Outgoing server (SMTP)")
                        readOnly: root.working || root.connected
                        error: root.problemKind === "not_found" && root.sendingProblem
                            ? qsTr("Mailbox cannot find %1. Check the server name.").arg(root.smtpHost) : ""
                        text: root.smtpHost
                        onTextChanged: root.smtpHost = text
                    }
                    PortField {
                        id: smtpPortField
                        readOnly: root.working || root.connected
                        port: root.smtpPort
                        onEdited: value => root.smtpPort = value
                    }
                    Segmented {
                        id: smtpSecurityField
                        Layout.columnSpan: 2
                        Layout.topMargin: -6
                        label: qsTr("Outgoing server security")
                        enabled: !root.working && !root.connected
                        options: [{ value: "tls", label: "TLS" }, { value: "starttls", label: "STARTTLS" }]
                        value: root.smtpSecurity
                        onActivated: v => root.smtpSecurity = v
                    }
                    TextField {
                        Layout.columnSpan: 2
                        Layout.fillWidth: true
                        label: qsTr("User name")
                        readOnly: root.working || root.connected
                        text: root.user
                        onTextChanged: root.user = text
                    }
                }

                // While the Google sign-in is off: why Gmail asks for an app password.
                Banner {
                    id: signInOffBanner
                    visible: root.shownView === "gmailPassword" && !root.googleSignIn
                    Layout.fillWidth: true
                    icon: "info"
                    text: qsTr("Until Google ends its review of Mailbox, an app\u00a0password connects mail and sending. The\u00a0calendar comes later.")
                }

                // SetupAddress: the address. It stays editable: a change starts again (T5).
                TextField {
                    id: addressField
                    visible: root.shownView === "address" || root.shownView === "gmailPassword"
                    Layout.fillWidth: true
                    label: qsTr("Email address")
                    // The app password page: the icons and the placeholders say which is which.
                    hideLabel: root.shownView === "gmailPassword"
                    icon: "mail"
                    placeholderText: root.shownView === "gmailPassword" ? qsTr("Email address") : "name@example.com"
                    readOnly: root.working || root.connected
                    error: root.problemKind === "invalid" ? qsTr("Type a full email address, for example name@example.com.") : ""
                    text: root.address
                    onTextChanged: root.address = text
                }
                // The app password page: how to make one, before its field.
                HelpCard {
                    id: appPasswordCard
                    visible: root.shownView === "gmailPassword"
                    Layout.fillWidth: true
                    title: qsTr("Make an app password")
                    headAction: qsTr("Open Google")
                    steps: [[qsTr("Type "), { strong: "Mailbox" }, qsTr(" as the app name.")],
                            [qsTr("Select "), { strong: qsTr("Create") }, qsTr(", then paste the 16\u00a0letters\u00a0below.")]]
                    onHeadActionClicked: root.openUrl(root.googlePages.appPasswords)
                    StepsAction {
                        id: noPasswordPageButton
                        text: qsTr("Google shows no App passwords page")
                        icon.name: "info"
                        onClicked: {
                            root.problem = null
                            root.step = "gmailHelp"
                        }
                    }
                }
                TextField {
                    id: passwordField
                    visible: root.shownView === "password" || root.shownView === "manual" || root.shownView === "gmailPassword"
                        || (root.shownView === "importSignIn" && root.importKind === "imap")
                    Layout.fillWidth: true
                    label: root.preset !== "" || root.shownView === "gmailPassword" ? qsTr("App password") : qsTr("Password")
                    hideLabel: root.shownView === "gmailPassword"
                    icon: "lock"
                    echoMode: TextInput.Password
                    placeholderText: root.shownView === "gmailPassword" ? qsTr("App password, 16\u00a0letters") : ""
                    readOnly: root.working || root.connected
                    hint: root.shownView === "importSignIn" ? root.appPasswordHint
                        : root.shownView !== "password" ? ""
                        : root.appPasswordHint !== "" ? root.appPasswordHint : root.help[""]
                    error: root.passwordError
                    text: root.password
                    onTextChanged: {
                        root.password = text
                        if (root.step === "gmailPassword" && root.problemKind === "password") root.problem = null
                    }
                    // A short app password says why once the person leaves the field or presses Enter.
                    Connections {
                        target: passwordField.input
                        function onEditingFinished() {
                            if (root.step === "gmailPassword" && root.password !== "") root.passwordTried = true
                        }
                    }
                }
                Button {
                    id: settingsLink
                    visible: root.settingsText !== ""
                    Layout.topMargin: -8
                    variant: "ghost"
                    size: "sm"
                    icon.name: "external"
                    text: root.settingsText
                    onClicked: root.openUrl(root.helpPage("app_password"))
                }
                Button {
                    id: importEditLink
                    readonly property bool ownEnter: true
                    visible: root.shownView === "importSignIn" && root.importKind === "imap"
                    Layout.topMargin: -8
                    variant: "ghost"
                    size: "sm"
                    icon.name: "pencil"
                    text: qsTr("Change server settings")
                    enabled: !root.working
                    onClicked: root.edit()
                }
                TextField {
                    id: bridgePasswordField
                    visible: root.shownView === "proton" && root.bridge === "password"
                    Layout.fillWidth: true
                    label: qsTr("Bridge password")
                    icon: "lock"
                    echoMode: TextInput.Password
                    readOnly: root.working
                    error: root.bridgePasswordError
                    text: root.password
                    onTextChanged: {
                        root.password = text
                        if (root.problemKind === "password") root.problem = null
                    }
                }
                // SetupCalendar notFound, checking, notCalendar: the calendar address.
                TextField {
                    id: calendarUrlField
                    visible: root.shownView === "calendar" && root.calendarAddressCard
                    Layout.fillWidth: true
                    label: qsTr("Calendar address")
                    icon: "calendar"
                    placeholderText: "https://dav.example.com/"
                    readOnly: root.working || root.connected
                    error: root.working ? ""
                        : root.calendarKind === "not_calendar" ? qsTr("%1 answered, but it has no calendars. Check the address with your provider.").arg(root.calendarHost)
                        : root.calendarKind === "invalid" ? qsTr("Enter the full address, starting with https://.")
                        : ""
                    text: root.calendarUrl
                    onTextChanged: root.calendarUrl = text
                }
                TextField {
                    id: calendarPasswordField
                    visible: root.shownView === "calendar" && root.calendarKind === "password"
                    Layout.fillWidth: true
                    label: qsTr("Calendar app password")
                    icon: "lock"
                    echoMode: TextInput.Password
                    readOnly: root.working || root.connected
                    text: root.calendarPassword
                    onTextChanged: root.calendarPassword = text
                }

                // What went wrong with no field of its own (F8–F13), and the limit (F14).
                Banner {
                    id: problemBanner
                    visible: root.banner !== null && root.bannerView
                    Layout.fillWidth: true
                    tone: root.banner ? root.banner.tone : ""
                    icon: root.banner ? root.banner.icon : "alert"
                    text: root.banner ? root.banner.text : ""
                    action: root.banner ? root.banner.action : ""
                    onActionClicked: root.edit()
                }
                Banner {
                    visible: root.shownView === "limits"
                    Layout.fillWidth: true
                    icon: "archive"
                    text: root.checked && !root.checked.can_move
                        ? qsTr("This server cannot move mail safely. You can read and send mail; Archive and Move are off for this account.")
                        : qsTr("Mailbox found no Archive folder. Archive is off until you choose a folder in Settings › Accounts.")
                }
                Banner {
                    visible: root.shownView === "calendar" && root.calendarKind === "offline" && !root.working
                    Layout.fillWidth: true
                    tone: "warning"
                    icon: "wifi-off"
                    text: qsTr("You are offline. Connect to the internet.")
                }

                // The primary action full width, the others under it as large ghosts.
                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    spacing: 6
                    Button {
                        id: primaryButton
                        // A browser sign-in shows it only after an error; a bad client
                        // file has no new try.
                        visible: root.primaryVisible
                        Layout.fillWidth: true
                        variant: "primary"
                        size: "lg"
                        icon.name: root.primaryIcon
                        enabled: root.primaryEnabled
                        loading: root.primaryLoading
                        loadingLabel: root.primaryLoadingText
                        text: root.primaryText
                        onClicked: root.primary()
                    }
                    // The quiet ways out, right under the primary.
                    QuietLinks {
                        id: quietLinks
                        Layout.alignment: Qt.AlignHCenter
                        Layout.topMargin: -2
                        links: root.shownLinks
                        onPicked: key => key === "password" ? root.useAppPassword()
                            : key === "ownapp" ? root.useOwnApp() : root.openGmail(root.gmailFrom)
                    }
                    // The Gmail page: the two other paths.
                    ProviderList {
                        id: waysList
                        visible: root.shownView === "gmail" && root.ownProject === ""
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        label: qsTr("Other ways to connect")
                        providers: [
                            { key: "password", name: qsTr("App password"), description: qsTr("No calendar. Needs 2\u2011Step Verification.") },
                            { key: "ownapp", name: qsTr("Your own Google app"), description: qsTr("No limits. About 10 minutes in Google Cloud.") }
                        ]
                        onPicked: key => key === "password" ? root.useAppPassword() : root.useOwnApp()
                    }
                    // The pages after a save: the account is in, so no Back.
                    Button {
                        id: secondaryButton
                        visible: (root.shownView === "gmailCalendar" && root.refusedBy === "none" && root.calendarSignIn !== "connected")
                            || root.shownView === "ownAppTesting"
                        Layout.fillWidth: true
                        variant: "ghost"
                        size: "lg"
                        text: root.shownView === "ownAppTesting" ? qsTr("Continue for now") : qsTr("Not now")
                        onClicked: root.shownView === "ownAppTesting" ? root.finishOwnApp(root.addedName) : root.finishGmail()
                    }
                    Button {
                        id: editButton
                        visible: (root.shownView === "found" && root.result === "unverified")
                            || (root.shownView === "password" && (root.result === "unverified" || root.result === "settings"))
                        Layout.fillWidth: true
                        variant: "ghost"
                        size: "lg"
                        text: qsTr("Edit")
                        onClicked: root.edit()
                    }
                    Button {
                        id: anotherAccountButton
                        visible: root.shownView === "confirm"
                        Layout.fillWidth: true
                        variant: "ghost"
                        size: "lg"
                        text: qsTr("Use another account")
                        enabled: root.busy !== "saving"
                        onClicked: root.useAnotherAccount()
                    }
                    // The import: the next account, with no account saved for this one.
                    Button {
                        id: importSkipButton
                        visible: root.importing && root.importSkipViews.includes(root.shownView) && !root.ownForCalendar
                        Layout.fillWidth: true
                        variant: "ghost"
                        size: "lg"
                        text: qsTr("Skip this account")
                        readonly property bool ownEnter: true
                        enabled: !root.working && !root.connected
                        onClicked: root.skipImport("")
                    }
                    Button {
                        id: backButton
                        visible: root.backVisible
                        Layout.fillWidth: true
                        variant: "ghost"
                        size: "lg"
                        text: root.backText
                        enabled: root.backEnabled
                        onClicked: root.back()
                    }
                }
            }
        }
    }

    // The quiet links under a primary (artboard GmailConnect, .gc-after): 12 px muted text with
    // a middle dot between them, the ghost button's hover and press, a 24 px hit area.
    component QuietLinks: RowLayout {
        id: linkRow
        property var links: []
        signal picked(string key)
        // The link of `key`, for tests: they click the real one.
        function link(key) {
            for (let i = 0; i < linkRepeater.count; i++) {
                const item = linkRepeater.itemAt(i)
                if (item && item.button.key === key) return item.button
            }
            return null
        }
        visible: links.length > 0
        spacing: 0
        Repeater {
            id: linkRepeater
            model: linkRow.links
            delegate: RowLayout {
                id: linkCell
                required property var modelData
                required property int index
                readonly property alias button: linkButton
                spacing: 0
                Label {
                    visible: linkCell.index > 0
                    style: Theme.text.caption
                    color: Theme.fgSubtle
                    text: "·"
                }
                T.AbstractButton {
                    id: linkButton
                    readonly property string key: linkCell.modelData.key
                    // Enter runs the link, not the page's primary.
                    readonly property bool ownEnter: true
                    implicitWidth: Math.round(implicitContentWidth + leftPadding + rightPadding)
                    implicitHeight: 24
                    leftPadding: 6
                    rightPadding: 6
                    hoverEnabled: true
                    text: linkCell.modelData.label
                    Accessible.role: Accessible.Button
                    Accessible.name: text
                    onClicked: linkRow.picked(key)
                    contentItem: Label {
                        style: Theme.text.caption
                        color: linkButton.hovered || linkButton.down ? Theme.fg : Theme.fgMuted
                        verticalAlignment: Text.AlignVCenter
                        text: linkButton.text
                    }
                    background: Rectangle {
                        radius: Theme.radiusXs
                        color: linkButton.down ? Theme.surfacePressed : linkButton.hovered ? Theme.surfaceHover : Qt.alpha(Theme.surfaceHover, 0)
                        StateFade on color { instant: () => linkButton.hovered || linkButton.down }
                        FocusRing {
                            visible: linkButton.visualFocus
                            radius: Theme.radiusXs
                        }
                    }
                }
            }
        }
    }

    // A help card's footer action (kit HelpCard ghost action with an icon): 8 px under the
    // steps, its text on the step text's column. Enter runs it, not the page's primary.
    component StepsAction: Button {
        readonly property bool ownEnter: true
        Layout.topMargin: -4
        variant: "ghost"
        size: "sm"
        onCard: true
    }

    // The chooser's three choices (artboard MailOnboard welcome): Google first and filled, then
    // Microsoft, then Other provider as a ghost.
    component ProviderButtons: ColumnLayout {
        property bool working: false
        property bool googleSignIn: true
        readonly property alias google: google
        readonly property alias microsoft: microsoft
        readonly property alias other: other
        signal picked(string key)
        spacing: 8
        Button {
            id: google
            Layout.fillWidth: true
            variant: "primary"
            size: "lg"
            icon.name: "google"
            text: parent.googleSignIn ? qsTr("Continue with Google") : qsTr("Continue with Gmail")
            tooltip: parent.googleSignIn ? "" : qsTr("Uses an app password until Google ends its review of Mailbox")
            // Above: below, it would cover the next choice.
            tooltipAbove: true
            Accessible.description: tooltip
            enabled: !parent.working
            onClicked: parent.picked("google")
        }
        Button {
            id: microsoft
            Layout.fillWidth: true
            size: "lg"
            icon.name: "microsoft"
            text: qsTr("Continue with Microsoft")
            enabled: !parent.working
            onClicked: parent.picked("microsoft")
        }
        Button {
            id: other
            Layout.fillWidth: true
            variant: "ghost"
            size: "lg"
            icon.name: "mail"
            text: qsTr("Other provider")
            enabled: !parent.working
            onClicked: parent.picked("other")
        }
    }

    // Facts as a plain list (MailOnboard calendar, .hb-facts): the label muted, then the value.
    component Facts: GridLayout {
        id: list
        property var facts: []
        Layout.fillWidth: true
        columns: 2
        columnSpacing: 12
        rowSpacing: 4
        Repeater {
            model: list.facts.length * 2
            Label {
                required property int index
                readonly property var fact: list.facts[Math.floor(index / 2)]
                Layout.fillWidth: index % 2 === 1
                Layout.minimumWidth: 0
                style: Theme.text.caption
                color: index % 2 === 0 ? Theme.fgMuted : Theme.fg
                elide: Text.ElideRight
                text: index % 2 === 0 ? fact.label : fact.value
            }
        }
    }

    // A port: digits only; once the person types one, the security no longer changes it.
    component PortField: TextField {
        property int port
        property bool typed: false
        signal edited(int value)
        Layout.preferredWidth: 92
        Layout.minimumWidth: 92
        Layout.maximumWidth: 92
        Layout.alignment: Qt.AlignTop
        label: qsTr("Port")
        text: String(port)
        input.validator: IntValidator { bottom: 1; top: 65535 }
        input.onTextEdited: {
            typed = true
            const value = parseInt(input.text)
            if (value > 0) edited(value)
        }
    }
}
