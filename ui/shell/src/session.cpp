#include "session.h"

#include <QGuiApplication>
#include <QClipboard>
#include <QCoreApplication>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QInputDevice>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QProcess>
#include <QStandardPaths>
#include <QVersionNumber>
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
    QDBusConnection::sessionBus().connect(QString(), u"/org/freedesktop/Notifications"_s, u"org.freedesktop.Notifications"_s,
                                          u"ActionInvoked"_s, this, SLOT(actionInvoked(uint, QString)));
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

QVariantList Session::news(const QString &since)
{
    QFile file(u":/CHANGELOG.md"_s);
    return file.open(QIODevice::ReadOnly) ? news(QString::fromUtf8(file.readAll()), since) : QVariantList();
}

QVariantList Session::news(const QString &text, const QString &since)
{
    const auto from = QVersionNumber::fromString(since);
    QVariantList list;
    QVariantMap one;
    QVariantList points;
    const auto add = [&points](QString text, bool head) {
        points << QVariantMap{{u"text"_s, text.remove(u'`').remove("**"_L1)}, {u"head"_s, head}};
    };
    const auto finish = [&] {
        if (!one.isEmpty()) {
            one.insert(u"points"_s, points);
            list << one;
        }
        one.clear();
        points.clear();
    };
    const auto lines = text.split(u'\n');
    for (const auto &line : lines) {
        if (line.startsWith("## "_L1)) {
            finish();
            const auto version = line.sliced(3).trimmed();
            if (!from.isNull() && QVersionNumber::fromString(version) <= from) {
                break;
            }
            one.insert(u"version"_s, version);
        } else if (one.isEmpty() || line.trimmed().isEmpty()) {
            continue;
        } else if (line.startsWith("- "_L1)) {
            add(line.sliced(2).trimmed(), false);
        } else if (line.startsWith("**"_L1)) {
            add(line.trimmed(), true);
        } else if (points.isEmpty() && !one.contains(u"title"_s)) {
            auto title = line.trimmed();
            if (title.endsWith(u'.')) {
                title.chop(1);
            }
            one.insert(u"title"_s, title);
        }
    }
    finish();
    return list;
}

QString Session::user()
{
    return isSimulated() ? u"deck"_s : qEnvironmentVariable("USER");
}

bool Session::canLock()
{
    return isSimulated() || !QStandardPaths::findExecutable(u"swaylock"_s).isEmpty();
}

QString Session::lockPicture()
{
    const auto dir = QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation) + u"/pideck"_s;
    QDir().mkpath(dir);
    return dir + u"/lock.jpg"_s;
}

void Session::lock(const QColor &accent)
{
    if (isSimulated()) {
        return;
    }
    // The compositor keeps the screen locked even if this program dies.
    const auto tone = accent.name().sliced(1);
    const auto ground = u"141413"_s;
    const auto alarm = u"e5484d"_s;
    QStringList arguments;
    if (const auto picture = lockPicture(); QFileInfo::exists(picture)) {
        arguments << u"--image"_s << picture << u"--scaling"_s << u"fill"_s;
    }
    arguments << QStringList{u"--daemonize"_s, u"--ignore-empty-password"_s, u"--show-failed-attempts"_s, u"--indicator-idle-visible"_s,
                          u"--indicator-radius"_s, u"70"_s, u"--indicator-thickness"_s, u"8"_s, u"--font"_s, u"Inter"_s};
    const std::initializer_list<std::pair<QString, QString>> colours{
        {u"--color"_s, ground},        {u"--inside-color"_s, ground},      {u"--inside-clear-color"_s, ground},
        {u"--inside-ver-color"_s, ground}, {u"--inside-wrong-color"_s, ground}, {u"--ring-color"_s, u"3a3936"_s},
        {u"--ring-clear-color"_s, tone},   {u"--ring-ver-color"_s, tone},      {u"--ring-wrong-color"_s, alarm},
        {u"--key-hl-color"_s, tone},       {u"--bs-hl-color"_s, alarm},        {u"--separator-color"_s, u"00000000"_s},
        {u"--line-color"_s, u"00000000"_s}, {u"--line-clear-color"_s, u"00000000"_s}, {u"--line-ver-color"_s, u"00000000"_s},
        {u"--line-wrong-color"_s, u"00000000"_s}, {u"--text-color"_s, u"f5f4ef"_s},   {u"--text-clear-color"_s, u"f5f4ef"_s},
        {u"--text-ver-color"_s, u"f5f4ef"_s},     {u"--text-wrong-color"_s, alarm}};
    for (const auto &[option, value] : colours) {
        arguments << option << value;
    }
    QProcess::startDetached(u"swaylock"_s, arguments);
}

void Session::powerOff()
{
    if (m_held) {
        Q_EMIT heldBack(u"off"_s);
        return;
    }
    Q_EMIT goingDown();
    askLogind(u"PowerOff"_s);
}

void Session::reboot()
{
    if (m_held) {
        Q_EMIT heldBack(u"restart"_s);
        return;
    }
    Q_EMIT goingDown();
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

void Session::offer(const QString &title, const QString &text, const QString &picture, const QStringList &actions)
{
    auto message = QDBusMessage::createMethodCall(u"org.freedesktop.Notifications"_s, u"/org/freedesktop/Notifications"_s,
                                                  u"org.freedesktop.Notifications"_s, u"Notify"_s);
    const QVariantMap hints{{u"urgency"_s, QVariant::fromValue(uchar(1))},
                            {u"image-path"_s, picture},
                            {u"desktop-entry"_s, u"io.github.screase3d.PiDeck"_s}};
    message << u"Pi-Deck"_s << 0U << u"io.github.screase3d.PiDeck"_s << title << text
            << (QStringList{u"default"_s, actions.value(1)} + actions) << hints << 10'000;
    auto *watcher = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(message, 5000), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher, picture, first = actions.value(0)] {
        watcher->deleteLater();
        if (const QDBusPendingReply<uint> id = *watcher; !id.isError()) {
            m_offers.insert(id.value(), picture);
            m_first = first;
        }
    });
}

void Session::actionInvoked(uint id, const QString &action)
{
    const auto picture = m_offers.take(id);
    if (!picture.isEmpty()) {
        Q_EMIT chosen(action == "default"_L1 ? m_first : action, picture);
    }
}

void Session::quit()
{
    QCoreApplication::quit();
}
