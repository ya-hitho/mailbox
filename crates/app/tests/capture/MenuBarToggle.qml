import QtQuick
import Mailbox
import Mailbox.Ui
import "../../../ui/tests/support"

// The menu bar item hidden (Settings › Notifications › Show Mailbox in the menu bar, off), then
// shown again after the event loop ran: the item must come back, and the app must not crash. It
// needs the real menu bar, so it runs on macOS in the GUI session with the cocoa platform:
//     python3 packaging/macos/bundle.py target/debug/mailbox-capture target/debug/MailboxCapture.app --version 0.0.0-dev --dev Devel
//     open -n target/debug/MailboxCapture.app --env MAILBOX_CAPTURE_PLATFORM=cocoa --env MAILBOX_QML_SOURCE=1 \
//          -o out.log --args file://$PWD/crates/app/tests/capture/MenuBarToggle.qml out.png 400 300
// "MENUBAR OK" in the log is the pass.
Item {
    id: test
    width: 400; height: 300
    readonly property bool busy: driver.busy
    StepDriver {
        id: driver
        timeout: 20000
        steps: [
            { what: "the item starts", then: () => {
                Tray.start("Mailbox Devel", "Open Mailbox", "New Message", "Quit Mailbox")
                Tray.setStatus("Inbox clear", "Mailbox: inbox clear")
                Tray.setIcon(false, true)
              } },
            { what: "it hides", until: () => test.settled(1500), then: () => Tray.setShown(false) },
            { what: "it shows again", until: () => test.settled(1500), then: () => Tray.setShown(true) },
            { what: "its glyph changes", until: () => test.settled(1500), then: () => {
                Tray.setIcon(true, true)
                Tray.setStatus("3 new in Unified Inbox", "Mailbox: 3 new")
              } },
            { what: "it hides and shows at once", until: () => test.settled(1500), then: () => {
                Tray.setShown(false)
                Tray.setShown(true)
              } },
            { what: "done", until: () => test.settled(1500), then: () => { console.log("MENUBAR OK"); Qt.quit() } }
        ]
    }
    property real since: 0
    function settled(ms) {
        if (!since) since = Date.now()
        if (Date.now() - since < ms) return false
        since = 0
        return true
    }
}
