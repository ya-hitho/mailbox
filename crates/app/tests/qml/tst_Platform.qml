import QtQuick
import Mailbox

// Run by crates/app/tests/qml.rs. Platform is the QML side of the Linux platform: QML asks it for
// the window frame, not Qt.platform.os.
Item {
    function check(ok, what) {
        if (!ok) console.error("FAIL: " + what)
    }

    Component.onCompleted: {
        check(typeof Platform.appWindowFrame === "boolean", "the app frame choice is a boolean")
        check(/^Arch Linux, /.test(AppInfo.systemLabel), "the system is Arch Linux: " + AppInfo.systemLabel)
        check(AppInfo.version.length > 0, "the app has a version")
    }
}
