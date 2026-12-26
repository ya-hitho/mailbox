#pragma once

#include <QtCore/QString>
#include <QtQml/QQmlApplicationEngine>

// QML live preview in debug builds, for Qt's `qmlpreview` tool. Dev only: the app calls
// these only when `qmlpreview` starts it (the `-qmljsdebugger` argument).

// Lets Qt start the QML debug services that `-qmljsdebugger` names. Call before the
// QGuiApplication exists.
void mailbox_app_enable_qml_debugging();

// Makes the engine read the QML files of the modules `Mailbox` and `Mailbox.Ui` from the crates'
// source folders, so `qmlpreview` sees and watches the files you edit. Files that are only in the
// compiled resources (shaders, images) still load from there. Call before the engine loads
// anything.
void mailbox_app_load_qml_from_source(QQmlApplicationEngine &engine, const QString &appDir,
                                      const QString &uiDir);
