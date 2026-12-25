#include "exchange.h"

#include "consoles.h"
#include "discs.h"
#include "door.h"
#include "session.h"

#include <QCoreApplication>
#include <QDir>
#include <QFileInfo>
#include <QMimeDatabase>
#include <QNetworkInterface>
#include <QQmlEngine>
#include <QRandomGenerator>
#include <QStandardPaths>
#include <QThreadPool>

#include <arpa/inet.h>
#include <sys/socket.h>
#include <unistd.h>

using namespace Qt::StringLiterals;

namespace {

constexpr int usualPort = 8475;
constexpr int patience = 15 * 60 * 1000;

} // namespace

Exchange *Exchange::create(QQmlEngine *, QJSEngine *)
{
    static auto *exchange = new Exchange(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(exchange, QJSEngine::CppOwnership);
    return exchange;
}

Exchange::Exchange(QObject *parent)
    : QObject(parent)
{
    m_quiet.setInterval(patience);
    m_quiet.setSingleShot(true);
    connect(&m_quiet, &QTimer::timeout, this, &Exchange::stop);
}

Exchange::~Exchange()
{
    m_thread.quit();
    m_thread.wait();
}

QString Exchange::ownAddress()
{
    QString best;
    const auto interfaces = QNetworkInterface::allInterfaces();
    for (const auto &interface : interfaces) {
        const auto flags = interface.flags();
        const auto name = interface.name();
        // Containers and tunnels have networks nobody else can reach.
        if (!flags.testFlag(QNetworkInterface::IsUp) || !flags.testFlag(QNetworkInterface::IsRunning)
            || flags.testFlag(QNetworkInterface::IsLoopBack) || flags.testFlag(QNetworkInterface::IsPointToPoint)
            || name.startsWith("docker"_L1) || name.startsWith("br-"_L1) || name.startsWith("veth"_L1)
            || name.startsWith("virbr"_L1) || name.startsWith("podman"_L1)) {
            continue;
        }
        const auto entries = interface.addressEntries();
        for (const auto &entry : entries) {
            if (entry.ip().protocol() == QAbstractSocket::IPv4Protocol && Door::isNear(entry.ip())) {
                if (interface.type() == QNetworkInterface::Wifi) {
                    return entry.ip().toString();
                }
                best = best.isEmpty() ? entry.ip().toString() : best;
            }
        }
    }
    return best;
}

QString Exchange::tunnelTo(const QHostAddress &address, int prefix)
{
    const auto own = address.toIPv4Address();
    if (own == 0 || prefix < 1 || prefix > 30) {
        return {};
    }
    // Any neighbour will do, nothing is sent. Only the system says which of
    // its own addresses it would use.
    const quint32 range = ~0U >> prefix;
    quint32 neighbour = own ^ 1U;
    if ((neighbour & range) == 0 || (neighbour & range) == range) {
        neighbour = own ^ 3U;
    }
    const int probe = ::socket(AF_INET, SOCK_DGRAM | SOCK_CLOEXEC, 0);
    if (probe < 0) {
        return {};
    }
    sockaddr_in to{};
    to.sin_family = AF_INET;
    to.sin_port = htons(usualPort);
    to.sin_addr.s_addr = htonl(neighbour);
    sockaddr_in from{};
    socklen_t size = sizeof from;
    const bool known = ::connect(probe, reinterpret_cast<sockaddr *>(&to), sizeof to) == 0
        && ::getsockname(probe, reinterpret_cast<sockaddr *>(&from), &size) == 0;
    ::close(probe);
    const QHostAddress used(ntohl(from.sin_addr.s_addr));
    if (!known || used == address) {
        return {};
    }
    const auto interfaces = QNetworkInterface::allInterfaces();
    for (const auto &interface : interfaces) {
        const auto entries = interface.addressEntries();
        for (const auto &entry : entries) {
            // A cable next to the Wi-Fi reaches the same network.
            if (entry.ip() == used && interface.flags().testFlag(QNetworkInterface::IsPointToPoint)) {
                return interface.name();
            }
        }
    }
    return {};
}

void Exchange::look()
{
    QString found;
    if (!Session::isSimulated()) {
        const QHostAddress own(ownAddress());
        const auto interfaces = QNetworkInterface::allInterfaces();
        for (const auto &interface : interfaces) {
            const auto entries = interface.addressEntries();
            for (const auto &entry : entries) {
                if (!own.isNull() && entry.ip() == own) {
                    found = tunnelTo(own, entry.prefixLength());
                }
            }
        }
    }
    if (found != m_detour) {
        m_detour = found;
        Q_EMIT detourChanged();
    }
}

void Exchange::start()
{
    if (running()) {
        return;
    }
    look();
    if (Session::isSimulated()) {
        m_port = usualPort;
        m_address = u"192.0.2.10:8475"_s;
        m_link = u"http://192.0.2.10:8475/k/simulation"_s;
        m_pin = u"471908"_s;
        m_received = {QVariantMap{{u"name"_s, u"Frost Crown.iso"_s}, {u"place"_s, u"games"_s}, {u"console"_s, u"PSP"_s}},
                      QVariantMap{{u"name"_s, u"manual.pdf"_s}, {u"place"_s, u"documents"_s}, {u"console"_s, QString()}}};
        Q_EMIT receivedChanged();
        Q_EMIT runningChanged();
        return;
    }
    const auto address = ownAddress();
    if (address.isEmpty()) {
        Q_EMIT failed(u"network"_s);
        return;
    }
    if (!m_door) {
        // Next to where the files will go, so that moving them costs nothing.
        const auto folder = QDir::homePath() + u"/.local/share/pideck/arriving"_s;
        m_door = new Door(folder);
        m_door->moveToThread(&m_thread);
        connect(&m_thread, &QThread::finished, m_door, &QObject::deleteLater);
        connect(m_door, &Door::opened, this, [this](int port) {
            m_port = port;
            if (port == 0) {
                Q_EMIT failed(u"port"_s);
                return;
            }
            m_address = ownAddress() + u':' + QString::number(port);
            m_link = u"http://"_s + m_address + u"/k/"_s + QString::fromLatin1(m_key);
            m_quiet.start();
            Q_EMIT runningChanged();
        });
        connect(m_door, &Door::entered, this, [this] {
            m_visited = true;
            Q_EMIT visitedChanged();
        });
        connect(m_door, &Door::locked, this, [this] {
            m_pin.clear();
            Q_EMIT runningChanged();
        });
        connect(m_door, &Door::used, &m_quiet, qOverload<>(&QTimer::start));
        connect(m_door, &Door::progressed, this, [this](const QString &name, qint64 done, qint64 total) {
            m_current = {{u"name"_s, name}, {u"done"_s, done}, {u"total"_s, total}};
            Q_EMIT currentChanged();
        });
        connect(m_door, &Door::arrived, this, &Exchange::sort);
        connect(m_door, &Door::broken, this, [this](const QString &name) {
            m_current.clear();
            Q_EMIT currentChanged();
            Q_EMIT broken(name);
        });
        connect(m_door, &Door::said, this, &Exchange::text);
        m_thread.start(QThread::LowPriority);
    }
    // 128 bits for the code, the number is only good for five attempts.
    QByteArray key(16, '\0');
    QRandomGenerator::system()->fillRange(reinterpret_cast<quint32 *>(key.data()), key.size() / 4);
    m_key = key.toHex();
    m_pin = QString::number(QRandomGenerator::system()->bounded(1'000'000)).rightJustified(6, u'0');
    m_visited = false;
    Q_EMIT visitedChanged();
    QMetaObject::invokeMethod(m_door, [door = m_door, key = m_key, pin = m_pin] { door->open(usualPort, key, pin); });
}

void Exchange::stop()
{
    m_quiet.stop();
    if (m_door) {
        QMetaObject::invokeMethod(m_door, &Door::close);
    }
    m_port = 0;
    m_address.clear();
    m_link.clear();
    m_pin.clear();
    m_key.clear();
    m_current.clear();
    m_offers.clear();
    tellDoor();
    Q_EMIT currentChanged();
    Q_EMIT offersChanged();
    Q_EMIT runningChanged();
}

void Exchange::setGames(const QString &games)
{
    if (games != m_games) {
        m_games = games;
        Q_EMIT gamesChanged();
    }
}

void Exchange::setPlain(bool plain)
{
    if (plain != m_plain) {
        m_plain = plain;
        Q_EMIT plainChanged();
    }
}

void Exchange::offer(const QStringList &paths)
{
    QThreadPool::globalInstance()->start([this, paths] {
        QVariantList added;
        for (const auto &path : paths) {
            // Folders would have to be packed first.
            if (const QFileInfo info(path); info.isFile()) {
                added << QVariantMap{{u"name"_s, info.fileName()}, {u"path"_s, path}, {u"size"_s, info.size()}};
            }
        }
        QMetaObject::invokeMethod(this, [this, added] {
            for (const auto &one : added) {
                if (!m_offers.contains(one)) {
                    m_offers << one;
                }
            }
            Q_EMIT offersChanged();
            start();
            tellDoor();
        });
    });
}

void Exchange::withdraw(const QString &path)
{
    m_offers.removeIf([&path](const QVariant &one) { return one.toMap().value(u"path"_s) == path; });
    tellDoor();
    Q_EMIT offersChanged();
}

void Exchange::tellDoor()
{
    QStringList paths;
    for (const auto &one : std::as_const(m_offers)) {
        paths << one.toMap().value(u"path"_s).toString();
    }
    if (m_door) {
        QMetaObject::invokeMethod(m_door, [door = m_door, paths] { door->offer(paths); });
    }
}

Exchange::Place Exchange::placeOf(const QString &name, const QString &path, const QString &games, bool plain)
{
    const auto standard = [](QStandardPaths::StandardLocation location) { return QStandardPaths::writableLocation(location); };
    const Place downloads{u"downloads"_s, {}, standard(QStandardPaths::DownloadLocation)};
    if (plain) {
        return downloads;
    }
    const auto game = [&games](const QString &console) {
        const auto *known = ::consoles::find(console);
        auto folder = known ? known->folders.value(0, console) : console;
        // The one that is there, however it is written.
        const auto there = QDir(games).entryList(QDir::Dirs | QDir::NoDotAndDotDot);
        for (const auto &one : there) {
            if (known && known->folders.contains(one.toLower())) {
                folder = one;
                break;
            }
        }
        return Place{u"games"_s, known ? known->name : console, games + u'/' + folder};
    };
    if (const auto console = ::consoles::consoleOf(name, {}); !console.isEmpty()) {
        return game(console);
    }
    // An image of a disc can be anything, but a PSP game says so itself.
    if (name.endsWith(".iso"_L1, Qt::CaseInsensitive) || name.endsWith(".cso"_L1, Qt::CaseInsensitive)
        || name.endsWith(".pbp"_L1, Qt::CaseInsensitive)) {
        return discs::read(path) ? game(u"psp"_s) : downloads;
    }
    const auto type = QMimeDatabase().mimeTypeForFile(name, QMimeDatabase::MatchExtension).name();
    if (type.startsWith("image/"_L1)) {
        return {u"pictures"_s, {}, standard(QStandardPaths::PicturesLocation)};
    }
    if (type.startsWith("audio/"_L1)) {
        return {u"music"_s, {}, standard(QStandardPaths::MusicLocation)};
    }
    if (type.startsWith("video/"_L1)) {
        return {u"videos"_s, {}, standard(QStandardPaths::MoviesLocation)};
    }
    if (type == "application/pdf"_L1 || type.contains("document"_L1) || type == "text/plain"_L1 || type == "text/markdown"_L1) {
        return {u"documents"_s, {}, standard(QStandardPaths::DocumentsLocation)};
    }
    return downloads;
}

QString Exchange::freeName(const QString &folder, const QString &name)
{
    const QFileInfo info(name);
    const auto ending = info.suffix().isEmpty() ? QString() : u'.' + info.suffix();
    const auto stem = info.completeBaseName();
    auto free = name;
    for (int i = 2; QFileInfo::exists(folder + u'/' + free); ++i) {
        free = u"%1 (%2)%3"_s.arg(stem).arg(i).arg(ending);
    }
    return free;
}

void Exchange::sort(const QString &name, const QString &path)
{
    m_current.clear();
    Q_EMIT currentChanged();
    QThreadPool::globalInstance()->start([this, name, path, games = m_games, plain = m_plain] {
        // The disc reader goes by the ending.
        const auto named = path + u'.' + QFileInfo(name).suffix();
        QFile::rename(path, named);
        const auto place = placeOf(name, named, games, plain);
        QDir().mkpath(place.folder);
        const auto free = freeName(place.folder, name);
        const auto target = place.folder + u'/' + free;
        // Copies if the folder lies on another disk.
        const bool good = QFile::rename(named, target) || (QFile::copy(named, target) && QFile::remove(named));
        QMetaObject::invokeMethod(this, [this, good, free, target, place] {
            if (!good) {
                Q_EMIT broken(free);
                return;
            }
            m_received.prepend(QVariantMap{{u"name"_s, free}, {u"path"_s, target}, {u"place"_s, place.kind}, {u"console"_s, place.console}});
            m_received = m_received.first(qMin<qsizetype>(m_received.size(), 30));
            Q_EMIT receivedChanged();
            Q_EMIT arrived(free, place.kind, place.console);
        });
    });
}
