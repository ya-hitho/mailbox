import QtQuick
import QtQuick.Templates as T
import Mailbox
import Mailbox.Ui

// The window buttons where the app draws them (Platform.appWindowFrame, with the title bar
// hidden): minimize, maximize or restore, and close at the window's top-right corner. They sit in
// the header of the pane at that corner, which keeps their width free (WindowFrame.buttonsRoom).
Item {
    id: root

    required property Window window
    // The ground around the islands: the buttons sit inside the top-right island. A maximized
    // window fills the corner with them, so a pointer thrown to the screen's corner hits close.
    property real inset: 0
    // The top-right island's corner.
    property real cornerRadius: 0

    readonly property real buttonWidth: 36
    readonly property real endSpace: 6
    // The width the header below keeps free (WindowFrame.buttonsRoom).
    readonly property real room: buttonWidth * 3 + endSpace
    readonly property real rowHeight: 48
    // The middle of the header's action row below, from the window's top: the glyphs sit on it,
    // in line with the header's own buttons.
    property real center: inset + rowHeight / 2

    readonly property bool maximized: window.visibility === Window.Maximized
    readonly property real edge: maximized ? 0 : inset
    readonly property real buttonTop: maximized ? 0 : Math.max(inset, center - rowHeight / 2)
    readonly property real buttonBottom: Math.max(inset, center - rowHeight / 2) + rowHeight

    implicitWidth: room + inset
    implicitHeight: buttonBottom

    component CaptionButton: T.AbstractButton {
        id: button
        property bool close: false
        property real cornerRadius: 0

        y: root.buttonTop
        width: root.buttonWidth + (close ? root.endSpace + root.inset - root.edge : 0)
        height: root.buttonBottom - root.buttonTop
        hoverEnabled: true
        focusPolicy: Qt.NoFocus
        Accessible.name: text

        readonly property bool lit: hovered || pressed
        property color ink: lit ? Theme.fg : Theme.fgMuted
        StateFade on ink { instant: () => button.lit }

        background: Item {
            Rectangle {
                x: Math.round((root.buttonWidth - width) / 2)
                y: Math.round(root.center - root.buttonTop - height / 2)
                width: Theme.controlSm
                height: Theme.controlSm
                radius: Theme.radiusSm
                color: !button.lit ? "transparent" : button.pressed ? Theme.surfacePressed : Theme.surfaceHover
                StateFade on color { instant: () => button.lit }
            }
        }
        contentItem: Item {
            Item {
                width: 10
                height: 10
                x: Math.round((root.buttonWidth - width) / 2)
                y: Math.round(root.center - root.buttonTop - height / 2)
            }
        }
    }

    Row {
        id: buttons
        anchors { top: parent.top; right: parent.right; rightMargin: root.edge }

        CaptionButton {
            id: minimize
            text: qsTr("Minimize")
            onClicked: root.window.showMinimized()
            Rectangle { y: 5; width: 10; height: 1; color: minimize.ink }
        }
        CaptionButton {
            id: maximize
            text: root.maximized ? qsTr("Restore down") : qsTr("Maximize")
            onClicked: root.maximized ? root.window.showNormal() : root.window.showMaximized()
            Rectangle {
                visible: !root.maximized
                anchors.fill: parent
                radius: 1
                color: "transparent"
                border { width: 1; color: maximize.ink }
            }
            Item {
                visible: root.maximized
                anchors.fill: parent
                Rectangle { x: 2; width: 7; height: 1; color: maximize.ink }
                Rectangle { x: 9; y: 1; width: 1; height: 7; color: maximize.ink }
                Rectangle {
                    y: 2
                    width: 8
                    height: 8
                    radius: 1
                    color: "transparent"
                    border { width: 1; color: maximize.ink }
                }
            }
        }
        CaptionButton {
            id: close
            close: true
            cornerRadius: root.maximized || root.buttonTop > root.inset ? 0 : root.cornerRadius
            text: qsTr("Close")
            onClicked: root.window.close()
            Repeater {
                model: [45, -45]
                Rectangle {
                    required property real modelData
                    anchors.centerIn: parent
                    width: 13
                    height: 1
                    rotation: modelData
                    antialiasing: true
                    color: close.ink
                }
            }
        }
    }
}
