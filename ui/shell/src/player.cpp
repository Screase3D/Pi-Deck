#include "player.h"

#include "session.h"

#include <QCoreApplication>
#include <QDBusArgument>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QQmlEngine>
#include <QRegularExpression>

using namespace Qt::StringLiterals;

namespace {

const auto prefix = u"org.mpris.MediaPlayer2."_s;
const auto objectPath = u"/org/mpris/MediaPlayer2"_s;
const auto interface = u"org.mpris.MediaPlayer2.Player"_s;
const auto properties = u"org.freedesktop.DBus.Properties"_s;
constexpr int timeout = 3000;

} // namespace

Player *Player::create(QQmlEngine *, QJSEngine *)
{
    static auto *player = new Player(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(player, QJSEngine::CppOwnership);
    return player;
}

Player::Player(QObject *parent)
    : QObject(parent)
{
    if (Session::isSimulated()) {
        m_service = prefix + u"simulation"_s;
        m_title = u"Storm Fisher"_s;
        m_artist = u"The Simulators"_s;
        return;
    }
    m_soon.setSingleShot(true);
    m_soon.setInterval(200);
    connect(&m_soon, &QTimer::timeout, this, &Player::refresh);
    // From every player, whatever its name.
    m_bus.connect({}, objectPath, properties, u"PropertiesChanged"_s, this, SLOT(onPropertiesChanged()));
    refresh();
}

void Player::onPropertiesChanged()
{
    m_soon.start();
}

void Player::refresh()
{
    if (Session::isSimulated()) {
        return;
    }
    const int round = ++m_round;
    const auto list = QDBusMessage::createMethodCall(u"org.freedesktop.DBus"_s, u"/org/freedesktop/DBus"_s,
                                                     u"org.freedesktop.DBus"_s, u"ListNames"_s);
    auto *watcher = new QDBusPendingCallWatcher(m_bus.asyncCall(list, timeout), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher, round] {
        watcher->deleteLater();
        const QDBusPendingReply<QStringList> names = *watcher;
        if (names.isError() || round != m_round) {
            return;
        }
        const auto players = names.value().filter(QRegularExpression(u'^' + QRegularExpression::escape(prefix)));
        if (!players.contains(m_service)) {
            m_service.clear();
            m_playing = false;
            Q_EMIT changed();
        }
        for (const auto &player : players) {
            read(player);
        }
    });
}

void Player::read(const QString &service)
{
    auto message = QDBusMessage::createMethodCall(service, objectPath, properties, u"GetAll"_s);
    message << interface;
    auto *watcher = new QDBusPendingCallWatcher(m_bus.asyncCall(message, timeout), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher, service] {
        watcher->deleteLater();
        const QDBusPendingReply<QVariantMap> reply = *watcher;
        if (reply.isError()) {
            return;
        }
        const auto state = reply.value();
        const auto status = state.value(u"PlaybackStatus"_s).toString();
        const bool plays = status == "Playing"_L1;
        // One that plays goes before one that is paused.
        const bool better = m_service.isEmpty() || m_service == service || (plays && !m_playing);
        if (!better) {
            return;
        }
        if (status == "Stopped"_L1) {
            if (m_service == service) {
                m_service.clear();
                m_playing = false;
                Q_EMIT changed();
            }
            return;
        }
        const auto song = qdbus_cast<QVariantMap>(state.value(u"Metadata"_s));
        m_service = service;
        m_playing = plays;
        m_title = song.value(u"xesam:title"_s).toString();
        m_artist = song.value(u"xesam:artist"_s).toStringList().join(u", "_s);
        if (m_title.isEmpty()) {
            m_title = service.mid(prefix.size()).section(u'.', 0, 0);
        }
        Q_EMIT changed();
    });
}

void Player::order(const QString &method)
{
    if (Session::isSimulated()) {
        if (method == "PlayPause"_L1) {
            m_playing = !m_playing;
            Q_EMIT changed();
        }
        return;
    }
    if (available()) {
        m_bus.asyncCall(QDBusMessage::createMethodCall(m_service, objectPath, interface, method), timeout);
        m_soon.start();
    }
}

void Player::playPause()
{
    order(u"PlayPause"_s);
}

void Player::next()
{
    order(u"Next"_s);
}

void Player::previous()
{
    order(u"Previous"_s);
}
