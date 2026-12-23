#include "streams.h"

#include "games.h"
#include "session.h"

#include <QCoreApplication>
#include <QDir>
#include <QFileInfo>
#include <QNetworkInterface>
#include <QNetworkReply>
#include <QProcess>
#include <QQmlEngine>
#include <QRegularExpression>
#include <QSettings>
#include <QStandardPaths>
#include <QThreadPool>
#include <QUdpSocket>
#include <QUrl>
#include <memory>

using namespace Qt::StringLiterals;

namespace {

constexpr auto flatpak = "com.moonlight_stream.Moonlight"_L1;
/// Moonlight asks computers on this port if they have no other.
constexpr int usualPort = 47989;
constexpr int patience = 100'000;

QString between(const QString &text, const QString &tag)
{
    const QRegularExpression pattern(u"<%1[^>]*>([^<]*)</%1>"_s.arg(tag));
    return pattern.match(text).captured(1).trimmed();
}

} // namespace

Streams *Streams::create(QQmlEngine *, QJSEngine *)
{
    static auto *streams = new Streams(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(streams, QJSEngine::CppOwnership);
    return streams;
}

Streams::Streams(QObject *parent)
    : QObject(parent)
{
    if (Session::isSimulated()) {
        m_installed = true;
        const auto app = [](int id, const QString &name, const QString &cover) {
            return QVariantMap{{u"id"_s, id}, {u"name"_s, name}, {u"cover"_s, cover.isEmpty() ? QString() : u"qrc:/images/"_s + cover + u"-small.jpg"_s}};
        };
        m_hosts = {QVariantMap{{u"id"_s, u"1"_s}, {u"name"_s, u"WORKSHOP"_s}, {u"state"_s, u"on"_s}, {u"wakes"_s, true}, {u"running"_s, QString()},
                               {u"apps"_s, QVariantList{app(1, u"Desktop"_s, {}), app(2, u"Steam Big Picture"_s, {}),
                                                        app(3, u"Night Express"_s, u"city"_s), app(4, u"Orbit Nine"_s, u"space"_s)}}},
                   QVariantMap{{u"id"_s, u"2"_s}, {u"name"_s, u"LIVING-ROOM"_s}, {u"state"_s, u"off"_s}, {u"wakes"_s, true}, {u"running"_s, QString()},
                               {u"apps"_s, QVariantList{app(1, u"Desktop"_s, {})}}}};
        return;
    }
    m_network.setTransferTimeout(1500);
    m_again.setInterval(5000);
    connect(&m_again, &QTimer::timeout, this, &Streams::ask);
    // Moonlight writes its settings in several steps.
    m_late.setInterval(500);
    m_late.setSingleShot(true);
    connect(&m_late, &QTimer::timeout, this, &Streams::refresh);
    connect(&m_watcher, &QFileSystemWatcher::fileChanged, &m_late, qOverload<>(&QTimer::start));
    connect(&m_watcher, &QFileSystemWatcher::directoryChanged, &m_late, qOverload<>(&QTimer::start));
    refresh();
}

Moonlight Streams::find()
{
    const auto home = QDir::homePath();
    const auto name = u"/Moonlight Game Streaming Project"_s;
    for (const auto &program : {u"moonlight-qt"_s, u"moonlight"_s}) {
        if (const auto path = QStandardPaths::findExecutable(program); !path.isEmpty()) {
            return {.program = path,
                    .before = {},
                    .settings = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + name + u"/Moonlight.conf"_s,
                    .covers = QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation) + name + u"/Moonlight/boxart"_s,
                    .entry = u"com.moonlight_stream.Moonlight.desktop"_s};
        }
    }
    if (QFileInfo::exists(u"/var/lib/flatpak/app/"_s + flatpak) || QFileInfo::exists(home + u"/.local/share/flatpak/app/"_s + flatpak)) {
        const auto own = home + u"/.var/app/"_s + flatpak;
        return {.program = u"flatpak"_s,
                .before = {u"run"_s, flatpak},
                .settings = own + u"/config"_s + name + u"/Moonlight.conf"_s,
                .covers = own + u"/cache"_s + name + u"/Moonlight/boxart"_s,
                .entry = u"com.moonlight_stream.Moonlight.desktop"_s};
    }
    return {};
}

QVariantList Streams::read(const QString &file, const QString &covers)
{
    QVariantList hosts;
    QSettings settings(file, QSettings::IniFormat);
    // The backup is only there while the other list is being written.
    const auto groups = settings.childGroups();
    const auto list = groups.contains("hostsbackup"_L1) ? u"hostsbackup"_s : u"hosts"_s;
    const int count = settings.beginReadArray(list);
    for (int i = 0; i < count; ++i) {
        settings.setArrayIndex(i);
        const auto id = settings.value(u"uuid"_s).toString();
        // Without a certificate the two have never been introduced.
        if (id.isEmpty() || settings.value(u"srvcert"_s).toByteArray().isEmpty()) {
            continue;
        }
        QVariantList addresses;
        for (const auto &kind : {u"local"_s, u"manual"_s, u"ipv6"_s, u"remote"_s}) {
            const auto address = settings.value(kind + u"address"_s).toString();
            const int port = settings.value(kind + u"port"_s, usualPort).toInt();
            const QVariantMap one{{u"address"_s, address}, {u"port"_s, port > 0 ? port : usualPort}};
            if (!address.isEmpty() && !addresses.contains(one)) {
                addresses << one;
            }
        }
        QVariantMap host{{u"id"_s, id}, {u"name"_s, settings.value(u"hostname"_s)}, {u"addresses"_s, addresses},
                         {u"mac"_s, settings.value(u"mac"_s).toByteArray()}};
        QVariantList apps;
        const int appCount = settings.beginReadArray(u"apps"_s);
        for (int j = 0; j < appCount; ++j) {
            settings.setArrayIndex(j);
            if (settings.value(u"hidden"_s).toBool() || settings.value(u"name"_s).toString().isEmpty()) {
                continue;
            }
            const int app = settings.value(u"id"_s).toInt();
            const auto cover = u"%1/%2/%3.png"_s.arg(covers, id).arg(app);
            // Moonlight keeps an empty file where it has found no picture.
            apps << QVariantMap{{u"id"_s, app},
                                {u"name"_s, settings.value(u"name"_s)},
                                {u"cover"_s, QFileInfo(cover).size() > 0 ? QUrl::fromLocalFile(cover).toString() : QString()}};
        }
        settings.endArray();
        host.insert(u"apps"_s, apps);
        host.insert(u"wakes"_s, !magicPacket(host.value(u"mac"_s).toByteArray()).isEmpty());
        hosts << host;
    }
    settings.endArray();
    return hosts;
}

void Streams::refresh()
{
    if (Session::isSimulated()) {
        return;
    }
    QThreadPool::globalInstance()->start([this] {
        const auto moonlight = find();
        const auto hosts = moonlight.ok() ? read(moonlight.settings, moonlight.covers) : QVariantList();
        QMetaObject::invokeMethod(this, [this, moonlight, hosts] { take(moonlight, hosts); });
    });
}

void Streams::take(const Moonlight &moonlight, const QVariantList &hosts)
{
    m_moonlight = moonlight;
    if (moonlight.ok()) {
        // The file is replaced with every change, its directory stays.
        const auto directory = QFileInfo(moonlight.settings).path();
        if (!m_watcher.directories().contains(directory)) {
            m_watcher.addPath(directory);
        }
        if (!m_watcher.files().contains(moonlight.settings)) {
            m_watcher.addPath(moonlight.settings);
        }
    }
    if (hosts == m_known && moonlight.ok() == m_installed) {
        return;
    }
    m_installed = moonlight.ok();
    m_known = hosts;
    show();
    if (m_watched) {
        ask();
    }
}

void Streams::show()
{
    QVariantList hosts;
    for (const auto &one : std::as_const(m_known)) {
        auto host = one.toMap();
        const auto state = m_states.value(host.value(u"id"_s).toString());
        host[u"state"_s] = state.value(u"state"_s).toString();
        QString running;
        const auto apps = host.value(u"apps"_s).toList();
        for (const auto &app : apps) {
            if (state.value(u"running"_s).toInt() != 0 && app.toMap().value(u"id"_s) == state.value(u"running"_s)) {
                running = app.toMap().value(u"name"_s).toString();
            }
        }
        host[u"running"_s] = running;
        host.remove(u"mac"_s);
        hosts << host;
    }
    m_hosts = hosts;
    Q_EMIT hostsChanged();
}

void Streams::setWatched(bool watched)
{
    if (watched == m_watched) {
        return;
    }
    m_watched = watched;
    Q_EMIT watchedChanged();
    if (Session::isSimulated()) {
        return;
    }
    if (watched) {
        refresh();
        ask();
        m_again.start();
    } else if (m_waking.isEmpty()) {
        m_again.stop();
    }
}

void Streams::setWishes(const QVariantMap &wishes)
{
    if (wishes != m_wishes) {
        m_wishes = wishes;
        Q_EMIT wishesChanged();
    }
}

QVariantMap Streams::parse(const QByteArray &answer)
{
    const auto text = QString::fromUtf8(answer);
    const auto state = between(text, u"state"_s);
    if (state.isEmpty()) {
        return {};
    }
    // Sunshine and GeForce Experience call it differently, but both say so.
    return {{u"state"_s, u"on"_s}, {u"running"_s, state.endsWith("_BUSY"_L1) ? between(text, u"currentgame"_s).toInt() : 0}};
}

void Streams::ask()
{
    if (!m_waking.isEmpty() && m_since.elapsed() > patience) {
        const auto name = m_waking.value(u"name"_s).toString();
        cancel();
        Q_EMIT unreachable(name);
    }
    for (const auto &one : std::as_const(m_known)) {
        const auto host = one.toMap();
        const auto id = host.value(u"id"_s).toString();
        const bool waited = m_waking.value(u"host"_s) == id;
        if (!m_watched && !waited) {
            continue;
        }
        if (waited && host.value(u"wakes"_s).toBool()) {
            // Some computers only listen a moment after they fell asleep.
            wake(host);
        }
        const auto addresses = host.value(u"addresses"_s).toList();
        const auto open = std::make_shared<int>(int(addresses.size()));
        for (const auto &address : addresses) {
            QUrl url;
            url.setScheme(u"http"_s);
            url.setHost(address.toMap().value(u"address"_s).toString());
            url.setPort(address.toMap().value(u"port"_s).toInt());
            url.setPath(u"/serverinfo"_s);
            url.setQuery(u"uniqueid=0123456789ABCDEF"_s);
            auto *reply = m_network.get(QNetworkRequest(url));
            connect(reply, &QNetworkReply::finished, this, [this, reply, id, open] {
                reply->deleteLater();
                const auto answer = reply->error() == QNetworkReply::NoError ? parse(reply->read(20'000)) : QVariantMap();
                if (!answer.isEmpty()) {
                    m_silent[id] = 0;
                    answered(id, answer);
                    // Whatever the other addresses say does not matter.
                    *open = 0;
                }
                if (--*open == 0) {
                    // One lost answer in a weak network says nothing.
                    if (++m_silent[id] >= 2 || !m_states.contains(id)) {
                        answered(id, {{u"state"_s, u"off"_s}});
                    }
                }
            });
        }
    }
}

void Streams::answered(const QString &host, const QVariantMap &answer)
{
    if (m_states.value(host) != answer) {
        m_states[host] = answer;
        show();
    }
    if (m_waking.value(u"host"_s) == host && answer.value(u"state"_s) == "on"_L1) {
        const auto app = m_waking.value(u"app"_s).toString();
        cancel();
        for (const auto &one : std::as_const(m_known)) {
            if (one.toMap().value(u"id"_s) == host) {
                run(one.toMap(), app);
            }
        }
    }
}

QByteArray Streams::magicPacket(const QByteArray &mac)
{
    if (mac.size() != 6 || mac == QByteArray(6, '\0')) {
        return {};
    }
    return QByteArray(6, '\xff') + mac.repeated(16);
}

void Streams::wake(const QVariantMap &host)
{
    const auto packet = magicPacket(host.value(u"mac"_s).toByteArray());
    QUdpSocket socket;
    const auto send = [&socket, &packet](const QHostAddress &address) {
        // The usual port and the one of Moonlight's own tool for Windows.
        for (const quint16 port : {quint16(9), quint16(47009)}) {
            socket.writeDatagram(packet, address, port);
        }
    };
    send(QHostAddress::Broadcast);
    const auto interfaces = QNetworkInterface::allInterfaces();
    for (const auto &interface : interfaces) {
        const auto entries = interface.addressEntries();
        for (const auto &entry : entries) {
            if (interface.flags().testFlag(QNetworkInterface::CanBroadcast) && !entry.broadcast().isNull()) {
                send(entry.broadcast());
            }
        }
    }
    const auto addresses = host.value(u"addresses"_s).toList();
    for (const auto &one : addresses) {
        // Names would have to be looked up first, that could take a while.
        if (const QHostAddress address(one.toMap().value(u"address"_s).toString()); !address.isNull()) {
            send(address);
        }
    }
}

QStringList Streams::arguments(const QString &host, const QString &app, const QVariantMap &wishes)
{
    QStringList arguments{u"stream"_s, host, app};
    const auto size = wishes.value(u"size"_s).toString();
    static const QRegularExpression exact(u"^\\d{3,4}x\\d{3,4}$"_s);
    if (size == "720"_L1 || size == "1080"_L1) {
        arguments << u"--"_s + size;
    } else if (exact.match(size).hasMatch()) {
        arguments << u"--resolution"_s << size;
    }
    if (const int fps = wishes.value(u"fps"_s).toInt(); fps > 0) {
        arguments << u"--fps"_s << QString::number(fps);
    }
    if (const int rate = wishes.value(u"rate"_s).toInt(); rate > 0) {
        arguments << u"--bitrate"_s << QString::number(rate * 1000);
    }
    if (const auto codec = wishes.value(u"codec"_s).toString(); codec == "HEVC"_L1 || codec == "H.264"_L1) {
        arguments << u"--video-codec"_s << codec;
    }
    return arguments << u"--display-mode"_s << u"fullscreen"_s;
}

void Streams::start(const QString &host, const QString &app)
{
    if (Session::isSimulated()) {
        return;
    }
    for (const auto &one : std::as_const(m_known)) {
        const auto known = one.toMap();
        if (known.value(u"id"_s) != host) {
            continue;
        }
        if (m_states.value(host).value(u"state"_s) == "on"_L1 || !known.value(u"wakes"_s).toBool()) {
            // Moonlight explains best why it cannot reach a computer.
            run(known, app);
            return;
        }
        m_waking = {{u"host"_s, host}, {u"app"_s, app}, {u"name"_s, known.value(u"name"_s)}};
        m_since.start();
        Q_EMIT wakingChanged();
        m_again.start(2000);
        ask();
    }
}

void Streams::cancel()
{
    if (m_waking.isEmpty()) {
        return;
    }
    m_waking.clear();
    m_again.setInterval(5000);
    if (!m_watched) {
        m_again.stop();
    }
    Q_EMIT wakingChanged();
}

void Streams::run(const QVariantMap &host, const QString &app)
{
    QVariantMap game{{u"path"_s, u"moonlight:"_s + host.value(u"id"_s).toString() + u'/' + app}, {u"title"_s, app},
                     {u"console"_s, u"stream"_s}, {u"consoleName"_s, host.value(u"name"_s)}, {u"profile"_s, u"keep"_s}};
    const auto apps = host.value(u"apps"_s).toList();
    for (const auto &one : apps) {
        if (one.toMap().value(u"name"_s) == app) {
            game.insert(u"cover"_s, one.toMap().value(u"cover"_s));
        }
    }
    const consoles::Launch launch{.program = m_moonlight.program,
                                  .arguments = m_moonlight.before + arguments(host.value(u"id"_s).toString(), app, m_wishes),
                                  .entry = m_moonlight.entry,
                                  .player = u"moonlight"_s};
    if (!Games::create(nullptr, nullptr)->run(launch, game, QDir::homePath())) {
        Q_EMIT failed(app);
    }
}

void Streams::quit(const QString &host)
{
    if (m_moonlight.ok()) {
        QProcess::startDetached(m_moonlight.program, m_moonlight.before + QStringList{u"quit"_s, host});
    }
}
