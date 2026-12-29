import QtCore
import QtQuick
import QtTest
import Mailbox
import "../../../ui/tests/support"

// Run by crates/app/tests/qml.rs. Settings › General no longer has a "Show Mailbox in" row:
// legacy showIn/menuBar keys are ignored, and the notification settings migrate to version 3.
Item {
    id: test
    readonly property bool busy: driver.busy

    function check(ok, what) {
        if (!ok) console.error("FAIL: " + what)
    }

    MailboxSettings { id: notifications; location: AppInfo.settingsFile; category: "notifications" }
    Component.onCompleted: {
        notifications.setValue("version", 1)
        notifications.setValue("menuBar", false)
        notifications.sync()
        loader.active = true
    }
    Loader {
        id: loader
        active: false
        sourceComponent: Main { width: 1280; height: 860 }
    }
    readonly property var main: loader.item

    function findIn(item, match) {
        if (!item || !item.visible) return null
        if (match(item)) return item
        for (const child of item.children ?? []) {
            const hit = findIn(child, match)
            if (hit) return hit
        }
        return null
    }
    function named(name) { return main ? findIn(main.contentItem, i => i.objectName === name) : null }

    StepDriver {
        id: driver
        windows: test.main ? [test.main] : []
        timeout: 5000
        steps: [
            { what: "the app is up", until: () => !!test.main && test.main.visible && test.main.mailOpen,
              then: () => test.main.openSettingsSection(qsTr("General")) },
            { what: "the legacy settings migrate", until: () => Number(notifications.value("version", 0)) === 3,
              then: () => check(Number(notifications.value("version", 0)) === 3, "the choices are at version 3") },
            { what: "General shows", until: () => !!test.named("senderFacesChoice"),
              then: () => {
                  check(test.named("showIn") === null, "the removed Show Mailbox in row is gone")
                  check(test.named("closeAction") !== null, "the close action row remains")
                  // The existing profile keeps its saved login choice (off), not the new default.
                  check(notifications.value("login", false) === false,
                        "the existing login choice stays off")
              } },
        ]
    }
}
