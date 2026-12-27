// args: --silent
import QtQuick
import Mailbox
import "../../../ui/tests/support"

// Run by crates/app/tests/qml.rs. `--silent` starts Mailbox hidden like a start at login.
// `toggleWindow()` shows the hidden window, hides it while active, and shows it again.
Item {
    id: test
    readonly property bool busy: driver.busy
    readonly property var main: mainWindow.item
    property var shell
    property bool fallbackPassed: false

    Loader { id: mainWindow; source: "qrc:/qt/qml/Mailbox/qml/Main.qml" }
    Timer { interval: 800; running: true; onTriggered: test.fallbackPassed = true }

    function shellOf(item) {
        if (item.compose && item.listPane) return item
        for (const child of item.children) {
            const found = shellOf(child)
            if (found) return found
        }
        return null
    }
    function check(ok, what) { if (!ok) console.error("FAIL: " + what) }

    StepDriver {
        id: driver
        windows: [test.main]
        steps: [
            { what: "the shell loads while --silent keeps the window hidden",
              until: () => test.main && test.fallbackPassed
                  && (test.shell = test.shellOf(test.main.contentItem))?.nav.accounts.length,
              then: () => {
                  check(!test.main.visible && !test.main.opened, "--silent did not reach AppInfo.startHidden")
                  test.main.runsInBackground = () => true
                  test.main.toggleWindow()
              } },
            { what: "toggleWindow shows the hidden window", until: () => test.main.visible },
            { what: "the shown window is active", until: () => test.main.active,
              then: () => test.main.toggleWindow() },
            { what: "toggleWindow hides the active window", until: () => !test.main.visible,
              then: () => {
                  check(!test.shell.compose.quitting, "toggleWindow quit instead of hiding")
                  test.main.toggleWindow()
              } },
            { what: "toggleWindow shows the hidden window again", until: () => test.main.visible },
        ]
    }
}
