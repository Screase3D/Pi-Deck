#include "network.h"

#include "session.h"

#include <QCoreApplication>
#include <QDBusArgument>
#include <QDBusMetaType>
#include <QDBusObjectPath>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDBusVariant>
#include <QQmlEngine>
#include <algorithm>
#include <arpa/inet.h>
#include <ifaddrs.h>
#include <memory>
#include <net/if.h>
#include <netinet/in.h>
#include <tuple>
#include <utility>

using namespace Qt::StringLiterals;

namespace {

const auto nm = u"org.freedesktop.NetworkManager"_s;
const auto nmPath = u"/org/freedesktop/NetworkManager"_s;
const auto properties = u"org.freedesktop.DBus.Properties"_s;
constexpr int timeout = 5000;
const auto settingsPath = u"/org/freedesktop/NetworkManager/Settings"_s;
const auto security = u"802-11-wireless-security"_s;
const auto wireless = u"802-11-wireless"_s;
// Numbers from the interface of NetworkManager.
constexpr uint keyPsk = 0x100;
constexpr uint keyEnterprise = 0x200;
constexpr uint keySae = 0x400;
constexpr uint deviceWifi = 2;
constexpr uint ownedByAgent = 1;

/// The first address that is not only for this computer.
QString ownAddress()
{
    ifaddrs *all = nullptr;
    if (getifaddrs(&all) != 0) {
        return {};
    }
    QString found;
    for (const auto *one = all; one && found.isEmpty(); one = one->ifa_next) {
        const auto name = QLatin1StringView(one->ifa_name);
        const bool made = name.startsWith("docker"_L1) || name.startsWith("br-"_L1) || name.startsWith("veth"_L1);
        // Tunnels go from point to point.
        if (!one->ifa_addr || one->ifa_addr->sa_family != AF_INET || (one->ifa_flags & (IFF_LOOPBACK | IFF_POINTOPOINT)) || made) {
            continue;
        }
        char text[INET_ADDRSTRLEN] = {};
        inet_ntop(AF_INET, &reinterpret_cast<const sockaddr_in *>(one->ifa_addr)->sin_addr, text, sizeof(text));
        found = QString::fromLatin1(text);
    }
    freeifaddrs(all);
    return found;
}

qreal bandOf(int mhz)
{
    return mhz >= 5925 ? 6 : mhz >= 5000 ? 5 : mhz > 0 ? 2.4 : 0;
}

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
        m_address = u"192.0.2.10"_s;
        m_wifiPresent = m_wifiOn = true;
        const auto one = [this](const QString &name, int strength, qreal band, bool secured, bool known) {
            m_networks << QVariantMap{{u"name"_s, name}, {u"strength"_s, strength}, {u"band"_s, band},
                                      {u"secured"_s, secured}, {u"known"_s, known}, {u"active"_s, name == m_name},
                                      {u"usable"_s, true}};
        };
        one(u"Simulation"_s, 72, 5, true, true);
        one(u"Workshop"_s, 58, 2.4, true, false);
        one(u"Guests"_s, 41, 2.4, false, false);
        return;
    }
    qDBusRegisterMetaType<Sections>();
    m_patience.setSingleShot(true);
    m_patience.setInterval(45'000);
    connect(&m_patience, &QTimer::timeout, this, [this] { finishJoin(u"unreachable"_s); });
    // One change of the network comes as many signals.
    m_soon.setSingleShot(true);
    m_soon.setInterval(300);
    connect(&m_soon, &QTimer::timeout, this, &Network::refresh);
    m_bus.connect(nm, nmPath, properties, u"PropertiesChanged"_s, this, SLOT(onPropertiesChanged()));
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
    if (object.isEmpty()) {
        handler({});
        return;
    }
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
        if (type == "wireguard"_L1 || type == "vpn"_L1) {
            // The tunnel goes through one of the others.
            readBelow(state, qdbus_cast<QList<QDBusObjectPath>>(state.value(u"ActiveConnections"_s)));
            return;
        }
        take(state, type);
    });
}

void Network::readBelow(QVariantMap state, QList<QDBusObjectPath> left)
{
    if (left.isEmpty()) {
        take(state, u"tunnel"_s);
        return;
    }
    const auto one = left.takeFirst();
    readAll(nm, one.path(), nm + u".Connection.Active"_s, [this, state, left, one](const QVariantMap &active) mutable {
        const auto type = active.value(u"Type"_s).toString();
        if (type == "802-11-wireless"_L1 || type == "802-3-ethernet"_L1) {
            state[u"PrimaryConnection"_s] = QVariant::fromValue(one);
            take(state, type);
        } else {
            readBelow(state, left);
        }
    });
}

void Network::take(const QVariantMap &state, const QString &type)
{
    m_wifiOn = state.value(u"WirelessEnabled"_s).toBool();
    m_wifiPresent = state.value(u"WirelessHardwareEnabled"_s).toBool();
    m_address = type.isEmpty() ? QString() : ownAddress();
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
}

void Network::readAccessPoint(const QString &device)
{
    readAll(nm, device, nm + u".Device.Wireless"_s, [this](const QVariantMap &wireless) {
        readAll(nm, path(wireless.value(u"ActiveAccessPoint"_s)), nm + u".AccessPoint"_s,
                [this](const QVariantMap &point) {
                    m_name = QString::fromUtf8(point.value(u"Ssid"_s).toByteArray());
                    m_strength = point.value(u"Strength"_s).toInt();
                    const int mhz = point.value(u"Frequency"_s).toInt();
                    m_band = bandOf(mhz);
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

void Network::ask(const QString &object, const QString &interface, const QString &method, const QVariantList &arguments,
                  Answer answer, Answer refusal)
{
    auto message = QDBusMessage::createMethodCall(nm, object, interface, method);
    message.setArguments(arguments);
    message.setInteractiveAuthorizationAllowed(true);
    auto *watcher = new QDBusPendingCallWatcher(m_bus.asyncCall(message, 60'000), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this,
            [watcher, answer = std::move(answer), refusal = std::move(refusal)] {
                watcher->deleteLater();
                const auto reply = watcher->reply();
                if (reply.type() != QDBusMessage::ErrorMessage) {
                    answer(reply);
                } else if (refusal) {
                    refusal(reply);
                }
            });
}

void Network::scan()
{
    if (m_scanning) {
        return;
    }
    m_scanning = true;
    Q_EMIT networksChanged();
    if (Session::isSimulated()) {
        QTimer::singleShot(900, this, [this] {
            m_scanning = false;
            Q_EMIT networksChanged();
        });
        return;
    }
    // Shows what is known already, the search takes a few seconds.
    readConnections();
    ask(nmPath, nm, u"GetDevices"_s, {}, [this](const QDBusMessage &reply) {
        const auto devices = qdbus_cast<QList<QDBusObjectPath>>(reply.arguments().value(0));
        // Asked every time, its path changes when NetworkManager starts again
        // or an adapter is plugged in.
        auto found = std::make_shared<bool>(false);
        for (const auto &device : devices) {
            readAll(nm, device.path(), nm + u".Device"_s, [this, found, path = device.path()](const QVariantMap &state) {
                if (state.value(u"DeviceType"_s).toUInt() == deviceWifi && !std::exchange(*found, true)) {
                    m_device = path;
                    readPoints();
                    search();
                }
            });
        }
    });
    QTimer::singleShot(5000, this, [this] {
        m_scanning = false;
        Q_EMIT networksChanged();
    });
}

void Network::search()
{
    const auto done = [this](const QDBusMessage &) { QTimer::singleShot(4000, this, &Network::readPoints); };
    ask(m_device, nm + u".Device.Wireless"_s, u"RequestScan"_s, {QVariantMap()}, done, done);
}

void Network::readConnections()
{
    ask(settingsPath, nm + u".Settings"_s, u"ListConnections"_s, {}, [this](const QDBusMessage &reply) {
        m_known.clear();
        const auto all = qdbus_cast<QList<QDBusObjectPath>>(reply.arguments().value(0));
        for (const auto &one : all) {
            ask(one.path(), nm + u".Settings.Connection"_s, u"GetSettings"_s, {},
                [this, path = one.path()](const QDBusMessage &answer) {
                    const auto settings = qdbus_cast<Sections>(answer.arguments().value(0));
                    const auto ssid = settings.value(wireless).value(u"ssid"_s).toByteArray();
                    if (!ssid.isEmpty()) {
                        m_known.insert(QString::fromUtf8(ssid), {path, settings});
                        showNetworks();
                    }
                });
        }
    });
}

void Network::readPoints()
{
    if (m_device.isEmpty()) {
        return;
    }
    ask(m_device, nm + u".Device.Wireless"_s, u"GetAllAccessPoints"_s, {}, [this](const QDBusMessage &reply) {
        const auto points = qdbus_cast<QList<QDBusObjectPath>>(reply.arguments().value(0));
        m_points.clear();
        m_open = int(points.size());
        for (const auto &point : points) {
            readAll(nm, point.path(), nm + u".AccessPoint"_s,
                    [this, path = point.path()](const QVariantMap &state) { addPoint(path, state); });
        }
    });
}

void Network::addPoint(const QString &object, const QVariantMap &state)
{
    Point point;
    point.path = object;
    point.ssid = state.value(u"Ssid"_s).toByteArray();
    point.strength = state.value(u"Strength"_s).toInt();
    point.band = bandOf(state.value(u"Frequency"_s).toInt());
    const uint keys = state.value(u"WpaFlags"_s).toUInt() | state.value(u"RsnFlags"_s).toUInt();
    point.secured = keys != 0 || (state.value(u"Flags"_s).toUInt() & 1) != 0;
    point.newer = (keys & keySae) != 0 && (keys & keyPsk) == 0;
    point.enterprise = (keys & keyEnterprise) != 0 && (keys & (keyPsk | keySae)) == 0;
    // Hidden ones have no name.
    const auto name = QString::fromUtf8(point.ssid);
    if (!name.isEmpty() && point.strength > m_points.value(name).strength) {
        m_points.insert(name, point);
    }
    if (--m_open <= 0) {
        showNetworks();
    }
}

void Network::showNetworks()
{
    m_networks.clear();
    for (auto it = m_points.cbegin(); it != m_points.cend(); ++it) {
        m_networks << QVariantMap{
            {u"name"_s, it.key()},
            {u"strength"_s, it->strength},
            {u"band"_s, it->band},
            {u"secured"_s, it->secured},
            {u"known"_s, m_known.contains(it.key())},
            {u"active"_s, m_kind == "wifi"_L1 && it.key() == m_name},
            {u"usable"_s, !it->enterprise || m_known.contains(it.key())},
        };
    }
    std::sort(m_networks.begin(), m_networks.end(), [](const QVariant &a, const QVariant &b) {
        const auto rank = [](const QVariantMap &n) {
            return std::tuple(n.value(u"active"_s).toBool(), n.value(u"known"_s).toBool(), n.value(u"strength"_s).toInt());
        };
        return rank(a.toMap()) > rank(b.toMap());
    });
    m_keyWithDesktop =
        m_kind == "wifi"_L1 && (m_known.value(m_name).settings.value(security).value(u"psk-flags"_s).toUInt() & ownedByAgent);
    Q_EMIT networksChanged();
}

void Network::connectTo(const QString &name, const QString &password)
{
    if (!m_connecting.isEmpty()) {
        return;
    }
    m_connecting = name;
    m_added.clear();
    Q_EMIT networksChanged();
    if (Session::isSimulated()) {
        QTimer::singleShot(1200, this, [this, name, password] {
            const bool wrong = password == "wrong"_L1;
            if (!wrong) {
                m_name = name;
                for (auto &one : m_networks) {
                    auto network = one.toMap();
                    network[u"active"_s] = network.value(u"name"_s) == name;
                    network[u"known"_s] = network.value(u"known"_s).toBool() || network.value(u"active"_s).toBool();
                    one = network;
                }
                Q_EMIT changed();
            }
            finishJoin(wrong ? u"password"_s : QString());
        });
        return;
    }
    const auto refused = [this](const QDBusMessage &reply) { finishJoin(reply.errorMessage()); };
    const auto device = QVariant::fromValue(QDBusObjectPath(m_device));
    const auto activate = [this, device, refused](const QString &connection) {
        ask(nmPath, nm, u"ActivateConnection"_s,
            {QVariant::fromValue(QDBusObjectPath(connection)), device, QVariant::fromValue(QDBusObjectPath(u"/"_s))},
            [this](const QDBusMessage &reply) { follow(path(reply.arguments().value(0))); }, refused);
    };
    const auto point = m_points.value(name);
    if (const auto it = m_known.constFind(name); it != m_known.cend()) {
        if (password.isEmpty()) {
            activate(it->path);
            return;
        }
        auto settings = it->settings;
        settings[security][u"psk"_s] = password;
        // Kept by NetworkManager itself, so that it works before anybody has
        // logged in.
        settings[security][u"psk-flags"_s] = 0U;
        ask(it->path, nm + u".Settings.Connection"_s, u"Update"_s, {QVariant::fromValue(settings)},
            [activate, target = it->path](const QDBusMessage &) { activate(target); }, refused);
        return;
    }
    Sections settings;
    settings[u"connection"_s] = {{u"id"_s, name}, {u"type"_s, wireless}};
    settings[wireless] = {{u"ssid"_s, point.ssid}};
    if (point.secured) {
        settings[security] = {{u"key-mgmt"_s, point.newer ? u"sae"_s : u"wpa-psk"_s}, {u"psk"_s, password}};
    }
    ask(nmPath, nm, u"AddAndActivateConnection"_s,
        {QVariant::fromValue(settings), device, QVariant::fromValue(QDBusObjectPath(point.path))},
        [this](const QDBusMessage &reply) {
            m_added = path(reply.arguments().value(0));
            follow(path(reply.arguments().value(1)));
        },
        refused);
}

void Network::follow(const QString &active)
{
    // Only from here on, the question for an administrator may take a while.
    m_patience.start();
    m_active = active;
    m_bus.connect(nm, active, nm + u".Connection.Active"_s, u"StateChanged"_s, this, SLOT(onActiveChanged(uint, uint)));
    // It may have been quicker than the signal.
    readAll(nm, active, nm + u".Connection.Active"_s, [this](const QVariantMap &state) {
        if (state.value(u"State"_s).toUInt() == 2) {
            finishJoin({});
        }
    });
}

void Network::onActiveChanged(uint state, uint reason)
{
    if (state == 2) {
        finishJoin({});
    } else if (state == 4) {
        // No secrets or a failed login both mean a wrong password.
        finishJoin(reason == 9 || reason == 10 ? u"password"_s : u"unreachable"_s);
    }
}

void Network::finishJoin(const QString &reason)
{
    if (m_connecting.isEmpty()) {
        return;
    }
    m_patience.stop();
    if (!m_active.isEmpty()) {
        m_bus.disconnect(nm, m_active, nm + u".Connection.Active"_s, u"StateChanged"_s, this,
                         SLOT(onActiveChanged(uint, uint)));
        m_active.clear();
    }
    const auto name = std::exchange(m_connecting, {});
    if (!reason.isEmpty() && !m_added.isEmpty()) {
        // One that never worked would only be in the way.
        ask(m_added, nm + u".Settings.Connection"_s, u"Delete"_s, {}, [](const QDBusMessage &) {});
    }
    m_added.clear();
    Q_EMIT networksChanged();
    if (reason.isEmpty()) {
        Q_EMIT joined(name);
    } else {
        Q_EMIT joinFailed(name, reason);
    }
    if (!Session::isSimulated()) {
        refresh();
        readConnections();
    }
}

void Network::forget(const QString &name)
{
    if (const auto it = m_known.constFind(name); it != m_known.cend()) {
        ask(it->path, nm + u".Settings.Connection"_s, u"Delete"_s, {}, [this](const QDBusMessage &) {
            refresh();
            readConnections();
        });
    }
}
