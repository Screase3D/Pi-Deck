#include "session.h"

#include <QGuiApplication>
#include <QClipboard>
#include <QCoreApplication>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QInputDevice>
#include <QProcess>
#include <QQmlEngine>

using namespace Qt::StringLiterals;

namespace {
bool simulation = false;
/// `pideck-session` knows it too.
constexpr int again = 75;
}

QString Session::clipboard()
{
    return QGuiApplication::clipboard()->text();
}

void Session::copy(const QString &text)
{
    QGuiApplication::clipboard()->setText(text);
}

void Session::setSimulated()
{
    simulation = true;
}

bool Session::isSimulated()
{
    return simulation;
}

Session *Session::create(QQmlEngine *, QJSEngine *)
{
    static auto *session = new Session(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(session, QJSEngine::CppOwnership);
    return session;
}

Session::Session(QObject *parent)
    : QObject(parent)
{
}

QString Session::version() const
{
    return QStringLiteral(PIDECK_VERSION);
}

bool Session::simulated() const
{
    return simulation;
}

bool Session::touch() const
{
    const auto devices = QInputDevice::devices();
    return std::any_of(devices.cbegin(), devices.cend(),
                       [](const QInputDevice *d) { return d->type() == QInputDevice::DeviceType::TouchScreen; });
}

void Session::askLogind(const QString &method)
{
    if (simulation) {
        Q_EMIT failed(tr("Not in the simulation."));
        return;
    }
    auto message = QDBusMessage::createMethodCall(u"org.freedesktop.login1"_s, u"/org/freedesktop/login1"_s,
                                                  u"org.freedesktop.login1.Manager"_s, method);
    message << true;
    message.setInteractiveAuthorizationAllowed(true);
    auto *watcher = new QDBusPendingCallWatcher(QDBusConnection::systemBus().asyncCall(message, 120'000), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher] {
        watcher->deleteLater();
        if (watcher->isError()) {
            Q_EMIT failed(watcher->error().message());
        }
    });
}

void Session::powerOff()
{
    askLogind(u"PowerOff"_s);
}

void Session::reboot()
{
    askLogind(u"Reboot"_s);
}

void Session::restartShell()
{
    if (qEnvironmentVariableIsSet("PIDECK_SESSION")) {
        // Ending normally would end the session. Anything else brings a new
        // interface, and other programs keep running.
        QCoreApplication::exit(again);
        return;
    }
    // After an update the file is a new one, so the path from /proc would
    // point to the deleted old one.
    auto arguments = QCoreApplication::arguments();
    const auto program = arguments.takeFirst();
    if (QProcess::startDetached(program, arguments)) {
        QCoreApplication::quit();
    } else {
        Q_EMIT failed(tr("Could not start Pi-Deck again."));
    }
}

void Session::notify(const QString &title, const QString &text, bool important)
{
    auto message = QDBusMessage::createMethodCall(u"org.freedesktop.Notifications"_s, u"/org/freedesktop/Notifications"_s,
                                                  u"org.freedesktop.Notifications"_s, u"Notify"_s);
    // Critical ones get through to a program that fills the screen.
    const QVariantMap hints{{u"urgency"_s, QVariant::fromValue(uchar(important ? 2 : 1))},
                            {u"desktop-entry"_s, u"io.github.screase3d.PiDeck"_s}};
    // A new one replaces the last one.
    message << u"Pi-Deck"_s << (important ? m_notification : 0U) << u"io.github.screase3d.PiDeck"_s << title << text << QStringList()
            << hints << 10'000;
    auto *watcher = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(message, 5000), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher, important] {
        watcher->deleteLater();
        if (const QDBusPendingReply<uint> id = *watcher; important && !id.isError()) {
            m_notification = id.value();
        }
    });
}

void Session::quit()
{
    QCoreApplication::quit();
}
