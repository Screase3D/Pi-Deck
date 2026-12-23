// The keyboard layouts the system knows, with their names in its language.
#pragma once

#include <QObject>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Layouts : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Maps with `id`, `name` and `variants`, which are maps with `id` and
    /// `name`. Empty until `load` is done.
    Q_PROPERTY(QVariantList all READ all NOTIFY changed)

public:
    static Layouts *create(QQmlEngine *, QJSEngine *);
    QVariantList all() const { return m_all; }
    Q_INVOKABLE void load();

    /// Reads a list of rules of XKB, `evdev.lst`.
    static QVariantList parse(const QString &text);

Q_SIGNALS:
    void changed();

private:
    explicit Layouts(QObject *parent);
    QVariantList m_all;
    bool m_asked = false;
};
