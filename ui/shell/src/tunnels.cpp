#include "tunnels.h"

#include "exchange.h"
#include "session.h"

#include <QCoreApplication>
#include <QDBusArgument>
#include <QDBusMetaType>
#include <QDBusObjectPath>
#include <QDBusPendingCallWatcher>
#include <QDir>
#include <QDirIterator>
#include <QFile>
#include <QFileInfo>
#include <QHostAddress>
#include <QJSEngine>
#include <QProcess>
#include <QRegularExpression>
#include <QStandardPaths>
#include <QTimer>
#include <algorithm>
#include <memory>
#include <utility>

using namespace Qt::StringLiterals;

namespace {

const auto nm = u"org.freedesktop.NetworkManager"_s;
const auto nmPath = u"/org/freedesktop/NetworkManager"_s;
const auto settingsPath = u"/org/freedesktop/NetworkManager/Settings"_s;
const auto properties = u"org.freedesktop.DBus.Properties"_s;
const auto wireguard = u"wireguard"_s;
/// Cables have 100 and Wi-Fi 600, the smaller one wins. A tunnel would have 50
/// and take the network away from the deck that it is in already.
constexpr qint64 lastWay = 2000;
// Numbers from the interface of NetworkManager.
constexpr uint activated = 2;
constexpr uint leaving = 3;
constexpr uint portal = 2;
/// A file for a tunnel is a few lines long.
constexpr qint64 largest = 64 * 1024;

/// 32 bytes, as WireGuard writes them.
bool isKey(const QString &text)
{
    const auto result = QByteArray::fromBase64Encoding(text.toLatin1(), QByteArray::AbortOnBase64DecodingErrors);
    return text.size() == 44 && result && result.decoded.size() == 32;
}

struct Address
{
    QString address;
    uint prefix = 0;
    bool six = false;
};

std::optional<Address> address(const QString &text)
{
    const auto parts = text.trimmed().split(u'/');
    const QHostAddress host(parts.first());
    if (host.isNull() || parts.size() > 2) {
        return {};
    }
    const bool six = host.protocol() == QAbstractSocket::IPv6Protocol;
    const uint most = six ? 128 : 32;
    bool number = true;
    const uint prefix = parts.size() == 2 ? parts[1].toUInt(&number) : most;
    return number && prefix <= most ? std::optional(Address{parts.first(), prefix, six}) : std::nullopt;
}

QStringList entries(const QString &text)
{
    QStringList list;
    const auto all = text.split(u',', Qt::SkipEmptyParts);
    for (const auto &one : all) {
        if (const auto entry = one.trimmed(); !entry.isEmpty()) {
            list << entry;
        }
    }
    return list;
}

} // namespace

Tunnels *Tunnels::create(QQmlEngine *, QJSEngine *)
{
    static auto *tunnels = new Tunnels(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(tunnels, QJSEngine::CppOwnership);
    return tunnels;
}

Tunnels::Tunnels(QObject *parent)
    : QObject(parent)
    , m_bus(QDBusConnection::systemBus())
{
    m_worker.setMaxThreadCount(1);
    if (Session::isSimulated()) {
        m_list = {QVariantMap{{u"id"_s, u"1"_s}, {u"name"_s, u"Home"_s}, {u"wireguard"_s, true}, {u"on"_s, false}, {u"busy"_s, false}}};
        m_place = u"2"_s;
        m_placeName = u"Simulation"_s;
        m_files = {QVariantMap{{u"path"_s, u"/home/deck/Downloads/workshop.conf"_s}, {u"name"_s, u"workshop"_s}}};
        return;
    }
    qDBusRegisterMetaType<Sections>();
    qDBusRegisterMetaType<QList<QVariantMap>>();
    m_soon.setSingleShot(true);
    m_soon.setInterval(400);
    connect(&m_soon, &QTimer::timeout, this, &Tunnels::refresh);
    m_bus.connect(nm, nmPath, properties, u"PropertiesChanged"_s, this, SLOT(onChanged()));
    m_bus.connect(nm, settingsPath, nm + u".Settings"_s, u"NewConnection"_s, this, SLOT(onChanged()));
    m_bus.connect(nm, settingsPath, nm + u".Settings"_s, u"ConnectionRemoved"_s, this, SLOT(onChanged()));
    // Any of the active ones, whatever its path.
    m_bus.connect(nm, QString(), nm + u".Connection.Active"_s, u"StateChanged"_s, this, SLOT(onChanged()));
    refresh();
}

Tunnels::~Tunnels()
{
    m_worker.waitForDone();
}

void Tunnels::onChanged()
{
    m_soon.start();
}

void Tunnels::ask(const QString &object, const QString &interface, const QString &method, const QVariantList &arguments,
                  Answer answer, Answer refusal)
{
    auto message = QDBusMessage::createMethodCall(nm, object, interface, method);
    message.setArguments(arguments);
    message.setAutoStartService(false);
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

void Tunnels::refresh()
{
    if (Session::isSimulated()) {
        return;
    }
    ask(nmPath, properties, u"GetAll"_s, {nm}, [this](const QDBusMessage &reply) {
        take(qdbus_cast<QVariantMap>(reply.arguments().value(0)));
    });
}

void Tunnels::take(const QVariantMap &state)
{
    m_portal = state.value(u"Connectivity"_s).toUInt() == portal;
    const auto active = qdbus_cast<QList<QDBusObjectPath>>(state.value(u"ActiveConnections"_s));
    // Collects the answers of this round and shows them all at once.
    struct Round
    {
        QList<Tunnel> known;
        QList<Active> active;
        int open = 1;
    };
    auto round = std::make_shared<Round>();
    const int number = ++m_round;
    const auto finish = [this, round, number] {
        if (--round->open == 0 && number == m_round) {
            m_known = round->known;
            m_active = round->active;
            show();
        }
    };
    for (const auto &one : active) {
        ++round->open;
        ask(one.path(), properties, u"GetAll"_s, {nm + u".Connection.Active"_s},
            [round, finish, path = one.path()](const QDBusMessage &reply) {
                const auto map = qdbus_cast<QVariantMap>(reply.arguments().value(0));
                round->active << Active{map.value(u"Uuid"_s).toString(), map.value(u"Id"_s).toString(),
                                        map.value(u"Type"_s).toString(), path, map.value(u"State"_s).toUInt(),
                                        map.value(u"Default"_s).toBool()};
                finish();
            },
            [finish](const QDBusMessage &) { finish(); });
    }
    ask(settingsPath, nm + u".Settings"_s, u"ListConnections"_s, {}, [this, round, finish](const QDBusMessage &reply) {
        const auto all = qdbus_cast<QList<QDBusObjectPath>>(reply.arguments().value(0));
        for (const auto &one : all) {
            ++round->open;
            ask(one.path(), nm + u".Settings.Connection"_s, u"GetSettings"_s, {},
                [round, finish, path = one.path()](const QDBusMessage &answer) {
                    const auto sections = qdbus_cast<Sections>(answer.arguments().value(0));
                    const auto connection = sections.value(u"connection"_s);
                    const auto type = connection.value(u"type"_s).toString();
                    if (type == wireguard || type == "vpn"_L1) {
                        Tunnel tunnel{connection.value(u"uuid"_s).toString(), connection.value(u"id"_s).toString(), path, type == wireguard, {}, false};
                        const auto peers = qdbus_cast<QList<QVariantMap>>(sections.value(wireguard).value(u"peers"_s));
                        for (const auto &peer : peers) {
                            tunnel.networks << peer.value(u"allowed-ips"_s).toStringList();
                        }
                        tunnel.modest = sections.value(u"ipv4"_s).value(u"route-metric"_s, -1).toLongLong() >= lastWay;
                        round->known << tunnel;
                    }
                    finish();
                },
                [finish](const QDBusMessage &) { finish(); });
        }
        finish();
    }, [finish](const QDBusMessage &) { finish(); });
}

void Tunnels::show()
{
    QVariantList list;
    std::ranges::sort(m_known, {}, &Tunnel::name);
    const auto own = Exchange::ownAddress();
    for (const auto &tunnel : std::as_const(m_known)) {
        const auto it = std::ranges::find_if(m_active, [&tunnel](const Active &a) { return a.id == tunnel.id && a.state < leaving; });
        const bool there = it != m_active.cend();
        list << QVariantMap{{u"id"_s, tunnel.id},
                            {u"name"_s, tunnel.name},
                            {u"wireguard"_s, tunnel.wireguard},
                            {u"on"_s, there},
                            {u"inside"_s, covers(tunnel.networks, own)},
                            {u"busy"_s, there && it->state != activated}};
    }
    if (list != m_list) {
        m_list = list;
        Q_EMIT listChanged();
    }
    // The network below them. The one everything goes through comes first.
    QString place;
    QString name;
    for (const auto &active : std::as_const(m_active)) {
        const bool below = active.type == "802-11-wireless"_L1 || active.type == "802-3-ethernet"_L1;
        if (below && active.state == activated && (place.isEmpty() || active.usual)) {
            place = active.id;
            name = active.name;
        }
    }
    if (place != m_place) {
        m_place = place;
        m_placeName = name;
        Q_EMIT placeChanged();
    }
    follow();
}

std::optional<bool> Tunnels::wanted(const QString &away, const QStringList &homes, const QString &place, bool on)
{
    if (away.isEmpty() || place.isEmpty()) {
        return {};
    }
    const bool foreign = !homes.contains(place);
    return foreign != on ? std::optional(foreign) : std::nullopt;
}

bool Tunnels::covers(const QStringList &networks, const QString &own)
{
    const QHostAddress address(own);
    return !address.isNull() && std::ranges::any_of(networks, [&address](const QString &one) {
        const auto network = QHostAddress::parseSubnet(one);
        return network.second >= 8 && address.isInSubnet(network);
    });
}

/// Once per place, so that a decision by hand counts until the next one.
void Tunnels::follow()
{
    if (m_place.isEmpty()) {
        m_followed.clear();
        return;
    }
    const auto tunnel = find(m_away);
    if (m_portal || m_place == m_followed || tunnel.isEmpty()) {
        return;
    }
    // The address may come a moment later. Some networks have none that counts
    // as near, those are foreign.
    if (Exchange::ownAddress().isEmpty() && m_patience++ < 10) {
        m_soon.start();
        return;
    }
    m_patience = 0;
    m_followed = m_place;
    // The other Wi-Fi of the same router is home as well. Through the tunnel
    // the deck would answer its neighbours by a detour they do not know.
    const auto homes = tunnel.value(u"inside"_s).toBool() ? m_homes + QStringList{m_place} : m_homes;
    if (const auto on = wanted(m_away, homes, m_place, tunnel.value(u"on"_s).toBool())) {
        set(m_away, *on);
        Q_EMIT switched(tunnel.value(u"name"_s).toString(), *on);
    }
}

void Tunnels::setAway(const QString &id)
{
    if (id != m_away) {
        m_away = id;
        // Whoever sets this up does not want to be switched over right now.
        if (!m_place.isEmpty()) {
            m_followed = m_place;
        }
        Q_EMIT rulesChanged();
    }
}

void Tunnels::setHomes(const QStringList &ids)
{
    if (ids != m_homes) {
        m_homes = ids;
        Q_EMIT rulesChanged();
    }
}

bool Tunnels::on() const
{
    return std::ranges::any_of(m_list, [](const QVariant &one) { return one.toMap().value(u"on"_s).toBool(); });
}

QVariantMap Tunnels::find(const QString &id) const
{
    for (const auto &one : m_list) {
        if (const auto map = one.toMap(); map.value(u"id"_s) == id) {
            return map;
        }
    }
    return {};
}

void Tunnels::set(const QString &id, bool on)
{
    if (Session::isSimulated()) {
        for (auto &one : m_list) {
            if (auto map = one.toMap(); map.value(u"id"_s) == id) {
                map[u"on"_s] = on;
                one = map;
            }
        }
        Q_EMIT listChanged();
        return;
    }
    const auto tunnel = std::ranges::find_if(m_known, [&id](const Tunnel &t) { return t.id == id; });
    if (tunnel == m_known.cend()) {
        return;
    }
    if (on) {
        activate(*tunnel);
        return;
    }
    const auto done = [this](const QDBusMessage &) { m_soon.start(); };
    const auto refused = [this, name = tunnel->name](const QDBusMessage &reply) {
        Q_EMIT failed(name, reply.errorMessage());
        refresh();
    };
    for (const auto &active : std::as_const(m_active)) {
        if (active.id == id && active.state < leaving) {
            ask(nmPath, nm, u"DeactivateConnection"_s, {QVariant::fromValue(QDBusObjectPath(active.path))}, done, refused);
        }
    }
}

void Tunnels::activate(const Tunnel &tunnel)
{
    const auto begin = [this, tunnel] {
        const auto none = QVariant::fromValue(QDBusObjectPath(u"/"_s));
        ask(nmPath, nm, u"ActivateConnection"_s, {QVariant::fromValue(QDBusObjectPath(tunnel.path)), none, none},
            [this](const QDBusMessage &) { m_soon.start(); },
            [this, name = tunnel.name](const QDBusMessage &reply) {
                Q_EMIT failed(name, reply.errorMessage());
                refresh();
            });
    };
    const auto tool = QStandardPaths::findExecutable(u"nmcli"_s);
    if (!tunnel.wireguard || tunnel.modest || tool.isEmpty()) {
        begin();
        return;
    }
    // One from before, or from elsewhere. nmcli keeps its secret key, which
    // nobody else gets to see.
    auto *change = new QProcess(this);
    const auto metric = QString::number(lastWay);
    connect(change, &QProcess::finished, this, [change, begin] {
        change->deleteLater();
        begin();
    });
    connect(change, &QProcess::errorOccurred, this, [change, begin](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart) {
            change->deleteLater();
            begin();
        }
    });
    QTimer::singleShot(8000, change, &QProcess::kill);
    change->start(tool, {u"connection"_s, u"modify"_s, u"uuid"_s, tunnel.id, u"ipv4.route-metric"_s, metric, u"ipv6.route-metric"_s, metric});
}

void Tunnels::remove(const QString &id)
{
    if (Session::isSimulated()) {
        m_list.removeIf([&id](const QVariant &one) { return one.toMap().value(u"id"_s) == id; });
        Q_EMIT listChanged();
        return;
    }
    for (const auto &tunnel : std::as_const(m_known)) {
        if (tunnel.id == id) {
            ask(tunnel.path, nm + u".Settings.Connection"_s, u"Delete"_s, {}, [this](const QDBusMessage &) { m_soon.start(); },
                [this, name = tunnel.name](const QDBusMessage &reply) { Q_EMIT failed(name, reply.errorMessage()); });
        }
    }
}

bool Tunnels::isTunnel(const QString &text)
{
    static const QRegularExpression head(u"^\\s*\\[Interface\\]\\s*$"_s, QRegularExpression::MultilineOption | QRegularExpression::CaseInsensitiveOption);
    static const QRegularExpression key(u"^\\s*PrivateKey\\s*="_s, QRegularExpression::MultilineOption | QRegularExpression::CaseInsensitiveOption);
    return text.contains(head) && text.contains(key);
}

std::optional<Sections> Tunnels::parse(const QString &text, const QString &name, bool *commands)
{
    QVariantMap tunnel;
    QList<QVariantMap> peers;
    QList<QVariantMap> addresses[2];
    QStringList servers[2];
    QStringList domains;
    bool interface = false;
    const auto lines = text.split(u'\n');
    for (auto line : lines) {
        if (const auto comment = line.indexOf(u'#'); comment >= 0) {
            line.truncate(comment);
        }
        line = line.trimmed();
        if (line.isEmpty()) {
            continue;
        }
        if (line.startsWith(u'[')) {
            interface = line.compare("[Interface]"_L1, Qt::CaseInsensitive) == 0;
            if (!interface) {
                if (line.compare("[Peer]"_L1, Qt::CaseInsensitive) != 0) {
                    return {};
                }
                peers << QVariantMap();
            }
            continue;
        }
        const auto equals = line.indexOf(u'=');
        if (equals < 0) {
            return {};
        }
        const auto key = line.first(equals).trimmed().toLower();
        const auto value = line.sliced(equals + 1).trimmed();
        bool number = true;
        if (interface) {
            if (key == "privatekey"_L1) {
                if (!isKey(value)) {
                    return {};
                }
                tunnel[u"private-key"_s] = value;
            } else if (key == "address"_L1) {
                for (const auto &one : entries(value)) {
                    const auto found = address(one);
                    if (!found) {
                        return {};
                    }
                    addresses[found->six] << QVariantMap{{u"address"_s, found->address}, {u"prefix"_s, found->prefix}};
                }
            } else if (key == "dns"_L1) {
                for (const auto &one : entries(value)) {
                    const QHostAddress server(one);
                    if (server.isNull()) {
                        domains << one;
                    } else {
                        servers[server.protocol() == QAbstractSocket::IPv6Protocol] << one;
                    }
                }
            } else if (key == "listenport"_L1) {
                tunnel[u"listen-port"_s] = value.toUInt(&number);
            } else if (key == "mtu"_L1) {
                tunnel[u"mtu"_s] = value.toUInt(&number);
            } else if (key == "fwmark"_L1) {
                if (value != "off"_L1) {
                    tunnel[u"fwmark"_s] = value.toUInt(&number, 0);
                }
            } else if (commands && (key.startsWith("post"_L1) || key.startsWith("pre"_L1))) {
                *commands = true;
            }
        } else if (peers.isEmpty()) {
            return {};
        } else {
            auto &peer = peers.last();
            if (key == "publickey"_L1 || key == "presharedkey"_L1) {
                if (!isKey(value)) {
                    return {};
                }
                peer[key == "publickey"_L1 ? u"public-key"_s : u"preshared-key"_s] = value;
                if (key == "presharedkey"_L1) {
                    // Kept by NetworkManager itself.
                    peer[u"preshared-key-flags"_s] = 0U;
                }
            } else if (key == "endpoint"_L1) {
                peer[u"endpoint"_s] = value;
            } else if (key == "allowedips"_L1) {
                auto allowed = peer.value(u"allowed-ips"_s).toStringList();
                for (const auto &one : entries(value)) {
                    if (!address(one)) {
                        return {};
                    }
                    allowed << one;
                }
                peer[u"allowed-ips"_s] = allowed;
            } else if (key == "persistentkeepalive"_L1) {
                peer[u"persistent-keepalive"_s] = value == "off"_L1 ? 0U : value.toUInt(&number);
            }
        }
        if (!number) {
            return {};
        }
    }
    const bool complete = std::ranges::all_of(peers, [](const QVariantMap &peer) { return peer.contains(u"public-key"_s); });
    if (!tunnel.contains(u"private-key"_s) || peers.isEmpty() || !complete || (addresses[0].isEmpty() && addresses[1].isEmpty())) {
        return {};
    }
    tunnel[u"private-key-flags"_s] = 0U;
    tunnel[u"peers"_s] = QVariant::fromValue(peers);

    // The kernel wants a short name without anything special.
    auto device = name.toLower();
    static const QRegularExpression special(u"[^a-z0-9]+"_s);
    device = (u"wg-"_s + device.replace(special, u"-"_s)).left(15);
    while (device.endsWith(u'-')) {
        device.chop(1);
    }
    Sections settings;
    settings[u"connection"_s] = {{u"id"_s, name}, {u"type"_s, wireguard}, {u"interface-name"_s, device}, {u"autoconnect"_s, false}};
    settings[wireguard] = tunnel;
    for (const bool six : {false, true}) {
        auto &section = settings[six ? u"ipv6"_s : u"ipv4"_s];
        if (addresses[six].isEmpty()) {
            section[u"method"_s] = u"disabled"_s;
            continue;
        }
        section[u"method"_s] = u"manual"_s;
        section[u"address-data"_s] = QVariant::fromValue(addresses[six]);
        section[u"route-metric"_s] = lastWay;
        if (!servers[six].isEmpty()) {
            section[u"dns-data"_s] = servers[six];
            if (!domains.isEmpty()) {
                section[u"dns-search"_s] = domains;
            }
        }
    }
    return settings;
}

void Tunnels::add(const QString &text, const QString &name, const QString &file)
{
    bool commands = false;
    const auto settings = parse(text, name, &commands);
    if (!settings) {
        Q_EMIT failed(name, u"text"_s);
        return;
    }
    if (Session::isSimulated()) {
        m_list << QVariantMap{{u"id"_s, name}, {u"name"_s, name}, {u"wireguard"_s, true}, {u"on"_s, false}, {u"busy"_s, false}};
        Q_EMIT listChanged();
        Q_EMIT added(name, file, commands);
        return;
    }
    ask(settingsPath, nm + u".Settings"_s, u"AddConnection"_s, {QVariant::fromValue(*settings)},
        [this, name, file, commands](const QDBusMessage &) {
            refresh();
            Q_EMIT added(name, file, commands);
        },
        [this, name](const QDBusMessage &reply) { Q_EMIT failed(name, reply.errorMessage()); });
}

void Tunnels::addText(const QString &text, const QString &name)
{
    add(text, name, {});
}

void Tunnels::addFile(const QString &file)
{
    m_worker.start([this, file] {
        QFile one(file);
        const auto text = one.open(QIODevice::ReadOnly) && one.size() <= largest ? QString::fromUtf8(one.readAll()) : QString();
        QMetaObject::invokeMethod(this, [this, file, text] { add(text, QFileInfo(file).completeBaseName(), file); });
    });
}

void Tunnels::dropFile(const QString &file)
{
    m_worker.start([this, file] {
        // Nothing but what was offered.
        QFile one(file);
        if (one.open(QIODevice::ReadOnly) && one.size() <= largest && isTunnel(QString::fromUtf8(one.readAll()))) {
            one.close();
            one.remove();
        }
    });
}

void Tunnels::look(const QStringList &folders)
{
    if (Session::isSimulated()) {
        return;
    }
    m_worker.start([this, folders] {
        QVariantList found;
        for (const auto &folder : folders) {
            QDirIterator all(folder, {u"*.conf"_s}, QDir::Files | QDir::Readable);
            while (all.hasNext() && found.size() < 20) {
                QFile file(all.next());
                if (file.size() <= largest && file.open(QIODevice::ReadOnly) && isTunnel(QString::fromUtf8(file.readAll()))) {
                    found << QVariantMap{{u"path"_s, file.fileName()}, {u"name"_s, QFileInfo(file).completeBaseName()}};
                }
            }
        }
        QMetaObject::invokeMethod(this, [this, found] {
            if (found != m_files) {
                m_files = found;
                Q_EMIT filesChanged();
            }
        });
    });
}
