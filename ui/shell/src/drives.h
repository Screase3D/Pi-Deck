// Sticks, cards and disks that can be plugged in, from UDisks.
#pragma once

#include "sections.h"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusObjectPath>
#include <QObject>
#include <QSet>
#include <QTimer>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>
#include <functional>

class QJSEngine;
class QQmlEngine;

class Drives : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Maps with `id`, `name`, `path` (empty while it is not mounted), `size`,
    /// `kind` (`usb`, `card` or `disk`) and `busy`.
    Q_PROPERTY(QVariantList list READ list NOTIFY changed)
    /// Mounts what is plugged in without being asked.
    Q_PROPERTY(bool eager READ eager WRITE setEager NOTIFY eagerChanged)

public:
    static Drives *create(QQmlEngine *, QJSEngine *);
    QVariantList list() const { return m_list; }
    bool eager() const { return m_eager; }
    void setEager(bool eager);
    /// The answer is `mounted` or `failed`.
    Q_INVOKABLE void mount(const QString &id);
    /// Afterwards it may be pulled out.
    Q_INVOKABLE void eject(const QString &id);

    /// What belongs on the list of all the things UDisks knows.
    static QVariantList pick(const ManagedObjects &objects);

Q_SIGNALS:
    void changed();
    void eagerChanged();
    void mounted(const QString &id, const QString &name, const QString &path, bool asked);
    void ejected(const QString &name);
    void failed(const QString &name, const QString &error);

private Q_SLOTS:
    void look();

private:
    explicit Drives(QObject *parent);
    using Answer = std::function<void(const QDBusMessage &)>;
    void call(const QString &path, const QString &interface, const QString &method, Answer answer, Answer refusal);
    void mountNow(const QString &id, bool asked);
    QVariantMap find(const QString &id) const;

    QDBusConnection m_bus;
    QTimer m_soon;
    QVariantList m_list;
    QSet<QString> m_busy;
    /// Known since the last look, only what is new is mounted by itself.
    QSet<QString> m_known;
    bool m_first = true;
    bool m_eager = false;
};
