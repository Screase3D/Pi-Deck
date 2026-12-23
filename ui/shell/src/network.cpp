#include "network.h"

#include "session.h"

#include <QCoreApplication>
#include <QDBusArgument>
#include <QDBusMessage>
#include <QDBusObjectPath>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDBusVariant>
#include <QQmlEngine>

using namespace Qt::StringLiterals;

namespace {

const auto nm = u"org.freedesktop.NetworkManager"_s;
const auto nmPath = u"/org/freedesktop/NetworkManager"_s;
const auto bluez = u"org.bluez"_s;
const auto adapterPath = u"/org/bluez/hci0"_s;
const auto adapter = u"org.bluez.Adapter1"_s;
const auto properties = u"org.freedesktop.DBus.Properties"_s;
constexpr int timeout = 5000;

QString path(const QVariant &value)
{
    return value.value<QDBusObjectPath>().path();
}

} // namespace

Network *Network::create(QQmlEngine *, QJSEngine *)
{
    static auto *network = new Network(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(network, QJSEngine::CppOwnership);
    return network;
}

Network::Network(QObject *parent)
    : QObject(parent)
    , m_bus(QDBusConnection::systemBus())
{
    if (Session::isSimulated()) {
        m_kind = u"wifi"_s;
        m_name = u"Simulation"_s;
        m_strength = 72;
        m_band = 5;
        m_wifiPresent = m_wifiOn = m_bluetoothPresent = true;
        return;
    }
    // One change of the network comes as many signals.
    m_soon.setSingleShot(true);
    m_soon.setInterval(300);
    connect(&m_soon, &QTimer::timeout, this, &Network::refresh);
    m_bus.connect(nm, nmPath, properties, u"PropertiesChanged"_s, this, SLOT(onPropertiesChanged()));
    m_bus.connect(bluez, adapterPath, properties, u"PropertiesChanged"_s, this, SLOT(onPropertiesChanged()));
    // The strength is not worth a signal each time.
    m_regular.setInterval(15'000);
    connect(&m_regular, &QTimer::timeout, this, &Network::refresh);
    m_regular.start();
    refresh();
}

void Network::onPropertiesChanged()
{
    m_soon.start();
}

void Network::readAll(const QString &service, const QString &object, const QString &interface, Handler handler)
{
    auto message = QDBusMessage::createMethodCall(service, object, properties, u"GetAll"_s);
    message << interface;
    // Looking must not start a service that is not running.
    message.setAutoStartService(false);
    auto *watcher = new QDBusPendingCallWatcher(m_bus.asyncCall(message, timeout), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [watcher, handler = std::move(handler)] {
        watcher->deleteLater();
        const QDBusPendingReply<QVariantMap> reply = *watcher;
        handler(reply.isError() ? QVariantMap() : reply.value());
    });
}

void Network::refresh()
{
    if (Session::isSimulated()) {
        return;
    }
    readAll(nm, nmPath, nm, [this](const QVariantMap &state) {
        const auto type = state.value(u"PrimaryConnectionType"_s).toString();
        m_wifiOn = state.value(u"WirelessEnabled"_s).toBool();
        m_wifiPresent = state.value(u"WirelessHardwareEnabled"_s).toBool();
        m_kind = state.isEmpty() ? QString()
            : type == "802-11-wireless"_L1 ? u"wifi"_s
            : type == "802-3-ethernet"_L1  ? u"ethernet"_s
            : type.isEmpty()               ? u"none"_s
                                           : u"ethernet"_s;
        if (m_kind != "wifi"_L1) {
            m_name.clear();
            m_strength = 0;
            m_band = 0;
            Q_EMIT changed();
            return;
        }
        readAll(nm, path(state.value(u"PrimaryConnection"_s)), nm + u".Connection.Active"_s,
                [this](const QVariantMap &active) {
                    const auto devices = qdbus_cast<QList<QDBusObjectPath>>(active.value(u"Devices"_s));
                    if (!devices.isEmpty()) {
                        readAccessPoint(devices.first().path());
                    }
                });
    });
    readAll(bluez, adapterPath, adapter, [this](const QVariantMap &state) {
        m_bluetoothPresent = !state.isEmpty();
        m_bluetoothOn = state.value(u"Powered"_s).toBool();
        Q_EMIT changed();
    });
}

void Network::readAccessPoint(const QString &device)
{
    readAll(nm, device, nm + u".Device.Wireless"_s, [this](const QVariantMap &wireless) {
        readAll(nm, path(wireless.value(u"ActiveAccessPoint"_s)), nm + u".AccessPoint"_s,
                [this](const QVariantMap &point) {
                    m_name = QString::fromUtf8(point.value(u"Ssid"_s).toByteArray());
                    m_strength = point.value(u"Strength"_s).toInt();
                    const int mhz = point.value(u"Frequency"_s).toInt();
                    m_band = mhz >= 5925 ? 6 : mhz >= 5000 ? 5 : mhz > 0 ? 2.4 : 0;
                    Q_EMIT changed();
                });
    });
}

void Network::write(const QString &service, const QString &object, const QString &interface, const QString &property,
                    bool on)
{
    if (Session::isSimulated()) {
        return;
    }
    auto message = QDBusMessage::createMethodCall(service, object, properties, u"Set"_s);
    message << interface << property << QVariant::fromValue(QDBusVariant(on));
    message.setInteractiveAuthorizationAllowed(true);
    auto *watcher = new QDBusPendingCallWatcher(m_bus.asyncCall(message), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher] {
        watcher->deleteLater();
        // Shows the truth again if it was refused.
        refresh();
    });
}

void Network::setWifiOn(bool on)
{
    m_wifiOn = on;
    if (Session::isSimulated()) {
        m_kind = on ? u"wifi"_s : u"none"_s;
    }
    Q_EMIT changed();
    write(nm, nmPath, nm, u"WirelessEnabled"_s, on);
}

void Network::setBluetoothOn(bool on)
{
    m_bluetoothOn = on;
    Q_EMIT changed();
    write(bluez, adapterPath, adapter, u"Powered"_s, on);
}
