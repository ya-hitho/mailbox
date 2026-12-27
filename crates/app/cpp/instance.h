#pragma once
class QQmlApplicationEngine;
class QString;
void mailbox_app_activate_window(const QString &token);
void mailbox_app_watch_launcher(QQmlApplicationEngine &engine, int socket);
void mailbox_app_launch(const QString &token, bool compose, const QString &mailto);
void mailbox_app_toggle_window(const QString &token);
void mailbox_app_notification_activated();
