#pragma once

#include <QHash>
#include <QObject>
#include <QString>
#include <QUrl>
#include <QVariant>
#include <QtQml/qqmlparserstatus.h>

/// QML `MailboxSettings`: the same declarative settings object as QtCore `Settings`, backed by
/// Mailbox's toolkit-free `app-core` store. Declared properties become keys in the selected
/// category; `value()` and `setValue()` reach dynamic keys.
class MailboxSettings : public QObject, public QQmlParserStatus
{
    Q_OBJECT
    Q_INTERFACES(QQmlParserStatus)
    Q_PROPERTY(QString category READ category WRITE setCategory NOTIFY categoryChanged FINAL)
    Q_PROPERTY(QUrl location READ location WRITE setLocation NOTIFY locationChanged FINAL)

public:
    explicit MailboxSettings(QObject *parent = nullptr);
    ~MailboxSettings() override;

    QString category() const;
    void setCategory(const QString &category);

    QUrl location() const;
    void setLocation(const QUrl &url);

    Q_INVOKABLE QVariant value(const QString &key, const QVariant &defaultValue = QVariant()) const;
    Q_INVOKABLE void setValue(const QString &key, const QVariant &value);
    Q_INVOKABLE void sync();

    void classBegin() override;
    void componentComplete() override;

signals:
    void categoryChanged();
    void locationChanged();

private slots:
    void propertyChanged();

private:
    void loadProperty(int index);
    void saveProperty(const QByteArray &name, const QVariant &value);

    QString m_category;
    QUrl m_location;
    bool m_loading = false;
    bool m_complete = false;
    QHash<int, QByteArray> m_signals;
};

/// Registers `MailboxSettings` in the `Mailbox` QML module. Called once before the first engine.
extern "C" void mailbox_register_settings_type();
