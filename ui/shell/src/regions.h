// Countries, and what usually goes with them: language, time and keyboard.
#pragma once

#include <QObject>
#include <QVariantList>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Regions : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Maps with `code`, such as DE, and `name` in the language of the country.
    Q_PROPERTY(QVariantList all READ all CONSTANT)

public:
    static Regions *create(QQmlEngine *, QJSEngine *);
    QVariantList all();
    /// `country`, `language`, `timezone` and `keyboard`, the way the daemon
    /// wants them.
    Q_INVOKABLE static QVariantMap of(const QString &code);
    Q_INVOKABLE static QString countryName(const QString &code);
    /// For example "Deutsch (Deutschland)" for `de_DE.UTF-8`.
    Q_INVOKABLE static QString languageName(const QString &locale);

private:
    using QObject::QObject;
    QVariantList m_all;
};
