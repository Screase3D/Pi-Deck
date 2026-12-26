// Devices without a cable: controllers, headphones and keyboards, from BlueZ.
#pragma once

#include "sections.h"

#include <QDBusConnection>
#include <QDBusContext>
#include <QDBusMessage>
#include <QDBusObjectPath>
#include <QHash>
#include <QMap>
#include <QObject>
#include <QTimer>
#include <QVariantList>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>
#include <functional>
#include <optional>

class QJSEngine;
class QQmlEngine;


class Bluetooth : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(bool present READ present NOTIFY changed)
    Q_PROPERTY(bool on READ on WRITE setOn NOTIFY changed)
    /// Also looks for new devices.
    Q_PROPERTY(bool searching READ searching WRITE setSearching NOTIFY changed)
    /// Maps with `path`, `name`, `kind`, `known`, `connected`, `busy`, `battery`
    /// (-1 if unknown) and `strength`. Known ones come first.
    Q_PROPERTY(QVariantList devices READ devices NOTIFY changed)
    /// While a device wants to be sure that it is the right one: `name`,
    /// `code` and `confirm`. Without `confirm` the code is typed on the device.
    Q_PROPERTY(QVariantMap question READ question NOTIFY questionChanged)

public:
    static Bluetooth *create(QQmlEngine *, QJSEngine *);
    bool present() const { return !m_adapter.isEmpty(); }
    bool on() const { return m_on; }
    void setOn(bool on);
    bool searching() const { return m_searching; }
    void setSearching(bool searching);
    QVariantList devices() const { return m_devices; }
    QVariantMap question() const { return m_question; }
    /// Makes a new device known first.
    Q_INVOKABLE void connectTo(const QString &path);
    Q_INVOKABLE void disconnectFrom(const QString &path);
    Q_INVOKABLE void forget(const QString &path);
    Q_INVOKABLE void answer(bool same);

Q_SIGNALS:
    void changed();
    void questionChanged();
    void connected(const QString &name);
    /// A known device has come or gone, by itself or because the user wanted it.
    /// The same map as in `devices`.
    void arrived(const QVariantMap &device);
    void left(const QVariantMap &device);
    /// Its battery is nearly empty. Once until it was charged.
    void weak(const QVariantMap &device);
    /// `reason` is `unreachable`, `refused` or a message.
    void failed(const QString &name, const QString &reason);

private Q_SLOTS:
    void look();

private:
    friend class PairingAgent;
    explicit Bluetooth(QObject *parent);
    using Answer = std::function<void(const QDBusMessage &)>;
    void call(const QString &path, const QString &interface, const QString &method, const QVariantList &arguments,
              int patience, Answer answer = {}, Answer refusal = {});
    void set(const QString &path, const QString &interface, const QString &property, const QVariant &value,
             Answer answer = {}, Answer refusal = {});
    void show(const ManagedObjects &objects);
    void turn(bool on);
    void powerUp(int tries);
    /// Tells what has changed since the last look.
    void compare();
    void reach(const QString &path, bool again);
    void finish(const QString &path, const QString &reason);
    void ask(const QVariantMap &question);
    QString nameOf(const QString &path) const;
    void registerAgent();

    QDBusConnection m_bus;
    QTimer m_soon;
    QString m_adapter;
    bool m_on = false;
    bool m_searching = false;
    bool m_agent = false;
    QStringList m_busy;
    /// Connected ones by their path. Empty before the first look.
    std::optional<QHash<QString, QVariantMap>> m_here;
    QStringList m_weak;
    QVariantList m_devices;
    QVariantMap m_question;
    std::optional<QDBusMessage> m_waiting;
};

/// BlueZ asks this one while a device is being paired.
class PairingAgent : public QObject, protected QDBusContext
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.bluez.Agent1")

public:
    explicit PairingAgent(Bluetooth *bluetooth)
        : QObject(bluetooth)
        , m_bluetooth(bluetooth)
    {
    }

public Q_SLOTS:
    Q_SCRIPTABLE void Release();
    Q_SCRIPTABLE QString RequestPinCode(const QDBusObjectPath &device);
    Q_SCRIPTABLE void DisplayPinCode(const QDBusObjectPath &device, const QString &code);
    Q_SCRIPTABLE uint RequestPasskey(const QDBusObjectPath &device);
    Q_SCRIPTABLE void DisplayPasskey(const QDBusObjectPath &device, uint code, ushort entered);
    Q_SCRIPTABLE void RequestConfirmation(const QDBusObjectPath &device, uint code);
    Q_SCRIPTABLE void RequestAuthorization(const QDBusObjectPath &device);
    Q_SCRIPTABLE void AuthorizeService(const QDBusObjectPath &device, const QString &service);
    Q_SCRIPTABLE void Cancel();

private:
    void refuse();
    Bluetooth *m_bluetooth;
};
