#include "mailbox_settings.h"

#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonValue>
#include <QJSValue>
#include <QMetaProperty>
#include <QRectF>
#include <QStringList>
#include <QtQml/qqml.h>
#include <climits>
#include <cstdio>

extern "C" {
char *mailbox_settings_get(const char *category, const char *key);
int mailbox_settings_set(const char *category, const char *key, const char *value_json);
int mailbox_settings_set_invalid(const char *category, const char *key);
void mailbox_settings_flush();
void mailbox_settings_free(char *text);
}

namespace {

QJsonValue variantToJson(const QVariant &value)
{
    if (!value.isValid())
        return QJsonValue(QJsonValue::Undefined);
    if (value.typeId() == qMetaTypeId<QJSValue>()) {
        const QJSValue js = value.value<QJSValue>();
        if (js.isUndefined())
            return QJsonValue(QJsonValue::Undefined);
        if (js.isNull())
            return QJsonValue(QJsonValue::Null);
        return variantToJson(js.toVariant());
    }
    switch (value.typeId()) {
    case QMetaType::Bool:
        return value.toBool();
    case QMetaType::Int:
    case QMetaType::UInt:
    case QMetaType::LongLong:
    case QMetaType::ULongLong:
        return QJsonValue(value.toLongLong());
    case QMetaType::Double:
    case QMetaType::Float:
        return value.toDouble();
    case QMetaType::QString:
        return value.toString();
    case QMetaType::QStringList: {
        QJsonArray array;
        for (const QString &item : value.toStringList())
            array.append(item);
        return array;
    }
    case QMetaType::QVariantList: {
        QJsonArray array;
        for (const QVariant &item : value.toList())
            array.append(variantToJson(item));
        return array;
    }
    case QMetaType::QVariantMap: {
        QJsonObject object;
        const QVariantMap map = value.toMap();
        for (auto it = map.cbegin(); it != map.cend(); ++it)
            object.insert(it.key(), variantToJson(it.value()));
        return object;
    }
    case QMetaType::QRectF: {
        const QRectF rect = value.toRectF();
        QJsonObject object;
        object.insert(QStringLiteral("x"), rect.x());
        object.insert(QStringLiteral("y"), rect.y());
        object.insert(QStringLiteral("width"), rect.width());
        object.insert(QStringLiteral("height"), rect.height());
        return object;
    }
    case QMetaType::QRect: {
        const QRect rect = value.toRect();
        QJsonObject object;
        object.insert(QStringLiteral("x"), rect.x());
        object.insert(QStringLiteral("y"), rect.y());
        object.insert(QStringLiteral("width"), rect.width());
        object.insert(QStringLiteral("height"), rect.height());
        return object;
    }
    default:
        return value.toString();
    }
}

QVariant jsonToVariant(const QJsonValue &value)
{
    switch (value.type()) {
    case QJsonValue::Null:
    case QJsonValue::Undefined:
        return QVariant();
    case QJsonValue::Bool:
        return value.toBool();
    case QJsonValue::Double: {
        const double number = value.toDouble();
        const qint64 integer = value.toInteger();
        if (static_cast<double>(integer) == number && integer >= INT_MIN && integer <= INT_MAX)
            return static_cast<int>(integer);
        return number;
    }
    case QJsonValue::String:
        return value.toString();
    case QJsonValue::Array: {
        QVariantList list;
        for (const QJsonValue &item : value.toArray())
            list.append(jsonToVariant(item));
        return list;
    }
    case QJsonValue::Object: {
        QVariantMap map;
        const QJsonObject object = value.toObject();
        for (auto it = object.cbegin(); it != object.cend(); ++it)
            map.insert(it.key(), jsonToVariant(it.value()));
        return map;
    }
    }
    return QVariant();
}

QVariant textToVariant(const QJsonValue &value, const char *target)
{
    if (!target)
        return jsonToVariant(value);
    if (qstrcmp(target, "QString") == 0) {
        if (value.isString())
            return value.toString();
        if (value.isBool())
            return value.toBool() ? QStringLiteral("true") : QStringLiteral("false");
        if (value.isDouble())
            return QString::number(value.toDouble(), 'g', 15);
        return QString();
    }
    if (qstrcmp(target, "bool") == 0) {
        if (value.isBool())
            return value.toBool();
        if (value.isString())
            return value.toString() == QStringLiteral("true");
        return value.toDouble() != 0.0;
    }
    if (qstrcmp(target, "int") == 0) {
        if (value.isDouble())
            return static_cast<int>(value.toDouble());
        if (value.isString())
            return value.toString().toInt();
        return 0;
    }
    if (qstrcmp(target, "double") == 0 || qstrcmp(target, "float") == 0 || qstrcmp(target, "qreal") == 0) {
        if (value.isDouble())
            return value.toDouble();
        if (value.isString())
            return value.toString().toDouble();
        return 0.0;
    }
    if (qstrcmp(target, "QRectF") == 0) {
        if (value.isArray()) {
            const QJsonArray array = value.toArray();
            if (array.size() == 4)
                return QRectF(array[0].toDouble(), array[1].toDouble(), array[2].toDouble(), array[3].toDouble());
        } else if (value.isObject()) {
            const QJsonObject object = value.toObject();
            return QRectF(object.value(QStringLiteral("x")).toDouble(),
                          object.value(QStringLiteral("y")).toDouble(),
                          object.value(QStringLiteral("width")).toDouble(),
                          object.value(QStringLiteral("height")).toDouble());
        }
        return QRectF();
    }
    if (qstrcmp(target, "QStringList") == 0) {
        if (value.isArray()) {
            QStringList list;
            for (const QJsonValue &item : value.toArray())
                list.append(item.toString());
            return list;
        }
        if (value.isString())
            return QStringList{value.toString()};
        return QStringList();
    }
    return jsonToVariant(value);
}

QJsonDocument parseGet(const char *text)
{
    if (!text)
        return QJsonDocument();
    const QByteArray bytes(text);
    return QJsonDocument::fromJson(bytes);
}

QByteArray jsonBytes(const QJsonValue &value)
{
    if (value.isArray())
        return QJsonDocument(value.toArray()).toJson(QJsonDocument::Compact).trimmed();
    if (value.isObject())
        return QJsonDocument(value.toObject()).toJson(QJsonDocument::Compact).trimmed();
    QJsonArray wrapper;
    wrapper.append(value);
    const QByteArray bytes = QJsonDocument(wrapper).toJson(QJsonDocument::Compact).trimmed();
    return bytes.mid(1, bytes.size() - 2);
}

} // namespace

MailboxSettings::MailboxSettings(QObject *parent)
    : QObject(parent)
{
}

MailboxSettings::~MailboxSettings() = default;

QString MailboxSettings::category() const
{
    return m_category;
}

void MailboxSettings::setCategory(const QString &category)
{
    if (m_category == category)
        return;
    m_category = category;
    emit categoryChanged();
}

QUrl MailboxSettings::location() const
{
    return m_location;
}

void MailboxSettings::setLocation(const QUrl &url)
{
    if (m_location == url)
        return;
    m_location = url;
    emit locationChanged();
}

QVariant MailboxSettings::value(const QString &key, const QVariant &defaultValue) const
{
    const QByteArray category = m_category.toUtf8();
    const QByteArray name = key.toUtf8();
    char *raw = mailbox_settings_get(category.constData(), name.constData());
    const QJsonDocument document = parseGet(raw);
    if (raw)
        mailbox_settings_free(raw);
    if (!document.isObject())
        return defaultValue;
    const QJsonObject object = document.object();
    const QString kind = object.value(QStringLiteral("k")).toString();
    if (kind == QStringLiteral("m"))
        return defaultValue;
    if (kind == QStringLiteral("i"))
        return QVariant();
    if (kind == QStringLiteral("n"))
        return QVariant();
    if (kind == QStringLiteral("s"))
        return object.value(QStringLiteral("v")).toString();
    if (kind == QStringLiteral("l"))
        return textToVariant(object.value(QStringLiteral("v")), "QStringList");
    if (kind == QStringLiteral("vl"))
        return jsonToVariant(object.value(QStringLiteral("v")));
    if (kind == QStringLiteral("map"))
        return jsonToVariant(object.value(QStringLiteral("v")));
    if (kind == QStringLiteral("r"))
        return textToVariant(object.value(QStringLiteral("v")), "QRectF");
    if (kind == QStringLiteral("o"))
        return object.value(QStringLiteral("v")).toString();
    return defaultValue;
}

void MailboxSettings::setValue(const QString &key, const QVariant &value)
{
    const QByteArray category = m_category.toUtf8();
    const QByteArray name = key.toUtf8();
    if (!value.isValid()) {
        mailbox_settings_set_invalid(category.constData(), name.constData());
        return;
    }
    const QJsonValue json = variantToJson(value);
    if (json.isUndefined()) {
        mailbox_settings_set_invalid(category.constData(), name.constData());
        return;
    }
    const QByteArray bytes = jsonBytes(json);
    mailbox_settings_set(category.constData(), name.constData(), bytes.constData());
}

void MailboxSettings::sync()
{
    mailbox_settings_flush();
}

void MailboxSettings::classBegin()
{
}

void MailboxSettings::componentComplete()
{
    m_complete = true;
    const QMetaObject *meta = metaObject();
    const int slotIndex = meta->indexOfSlot(QMetaObject::normalizedSignature("propertyChanged()").constData());
    for (int i = 0; i < meta->propertyCount(); ++i) {
        const QMetaProperty property = meta->property(i);
        const QByteArray name(property.name());
        if (name == "objectName" || name == "category" || name == "location")
            continue;
        loadProperty(i);
        const int signalIndex = property.notifySignalIndex();
        if (signalIndex >= 0 && slotIndex >= 0) {
            m_signals.insert(signalIndex, name);
            QMetaObject::connect(this, signalIndex, this, slotIndex, Qt::DirectConnection);
        }
    }
}

void MailboxSettings::loadProperty(int index)
{
    const QMetaProperty property = metaObject()->property(index);
    const QByteArray name(property.name());
    const QByteArray category = m_category.toUtf8();
    char *raw = mailbox_settings_get(category.constData(), name.constData());
    const QJsonDocument document = parseGet(raw);
    if (raw)
        mailbox_settings_free(raw);
    if (!document.isObject())
        return;
    const QJsonObject object = document.object();
    const QString kind = object.value(QStringLiteral("k")).toString();
    if (kind == QStringLiteral("m") || kind == QStringLiteral("i") || kind == QStringLiteral("n"))
        return;
    const QVariant loaded = textToVariant(object.value(QStringLiteral("v")), property.typeName());
    m_loading = true;
    setProperty(name.constData(), loaded);
    m_loading = false;
}

void MailboxSettings::propertyChanged()
{
    if (m_loading || !m_complete)
        return;
    const int signalIndex = senderSignalIndex();
    const QByteArray name = m_signals.value(signalIndex);
    if (name.isEmpty())
        return;
    saveProperty(name, property(name.constData()));
}

void MailboxSettings::saveProperty(const QByteArray &name, const QVariant &value)
{
    const QByteArray category = m_category.toUtf8();
    if (!value.isValid()) {
        mailbox_settings_set_invalid(category.constData(), name.constData());
        return;
    }
    const QJsonValue json = variantToJson(value);
    if (json.isUndefined()) {
        mailbox_settings_set_invalid(category.constData(), name.constData());
        return;
    }
    const QByteArray bytes = jsonBytes(json);
    mailbox_settings_set(category.constData(), name.constData(), bytes.constData());
}

extern "C" void mailbox_register_settings_type()
{
    qmlRegisterType<MailboxSettings>("Mailbox", 1, 0, "MailboxSettings");
}
