#include "desk.h"

#include "controllers.h"

#include <QCoreApplication>
#include <QDBusConnection>
#include <QDateTime>
#include <QDir>
#include <QGuiApplication>
#include <QDBusMessage>
#include <QDBusPendingCall>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QQmlEngine>
#include <QStandardPaths>
#include <QUrl>
#include <algorithm>
#include <utility>

using namespace Qt::StringLiterals;

namespace {

const auto shellService = u"io.github.screase3d.PiDeck.Shell"_s;
const auto shellPath = u"/io/github/screase3d/PiDeck/Shell"_s;

} // namespace

bool Desk::isAlone()
{
    return qEnvironmentVariableIsSet("PIDECK_SESSION");
}

Desk *Desk::create(QQmlEngine *, QJSEngine *)
{
    static auto *desk = new Desk(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(desk, QJSEngine::CppOwnership);
    return desk;
}

Desk::Desk(QObject *parent)
    : QObject(parent)
{
    m_patience.setSingleShot(true);
    m_patience.setInterval(25'000);
    connect(&m_patience, &QTimer::timeout, this, [this] { m_expected.clear(); });
    m_rest.setSingleShot(true);
    connect(&m_rest, &QTimer::timeout, this, [this] {
        // Somebody may have used a controller in the meantime.
        const qint64 left = m_lastUsed.isValid() ? m_restAfter * 1000LL - m_lastUsed.elapsed() : 0;
        if (left > 0) {
            m_rest.start(int(left));
        } else {
            screenOff();
        }
    });
    if (!isAlone()) {
        return;
    }
    auto bus = QDBusConnection::sessionBus();
    bus.registerObject(shellPath, this, QDBusConnection::ExportScriptableSlots);
    bus.registerService(shellService);

    connect(&m_helper, &QProcess::readyReadStandardOutput, this, &Desk::read);
    m_leaving.setSingleShot(true);
    m_leaving.setInterval(700);
    connect(&m_leaving, &QTimer::timeout, this, &Desk::leavingChanged);
    m_again.setSingleShot(true);
    m_again.setInterval(2000);
    connect(&m_again, &QTimer::timeout, this, &Desk::startHelper);
    connect(&m_helper, &QProcess::finished, this, [this] {
        takeWindows({});
        m_again.start();
    });
    m_helper.setProcessChannelMode(QProcess::ForwardedErrorChannel);
    startHelper();
}

Desk::~Desk()
{
    m_helper.disconnect(this);
    m_helper.closeWriteChannel();
    if (m_helper.state() != QProcess::NotRunning && !m_helper.waitForFinished(500)) {
        m_helper.kill();
        m_helper.waitForFinished(500);
    }
}

void Desk::startHelper()
{
    const auto near = QStandardPaths::findExecutable(u"pideck-session"_s, {QCoreApplication::applicationDirPath()});
    m_buffer.clear();
    m_helper.start(near.isEmpty() ? u"pideck-session"_s : near, {u"helper"_s});
    sendAll();
}

void Desk::sendAll()
{
    send(QJsonObject{{u"handle"_s, QJsonObject::fromVariantMap(m_grip)}});
    send(QJsonObject{{u"alarm"_s, m_alarm}});
    if (!m_look.isEmpty()) {
        send(QJsonObject{{u"look"_s, QJsonObject::fromVariantMap(m_look)}});
    }
    if (!m_values.isEmpty()) {
        send(QJsonObject{{u"values"_s, QJsonObject::fromVariantMap(m_values)}});
    }
    if (!m_bar.isEmpty()) {
        send(QJsonObject{{u"bar"_s, QJsonObject::fromVariantMap(m_bar)}});
    }
    if (!m_input.isEmpty()) {
        send(QJsonObject{{u"input"_s, QJsonObject::fromVariantMap(m_input)}});
    }
    if (!m_pad.isEmpty()) {
        send(QJsonObject{{u"pad"_s, QJsonObject::fromVariantMap(m_pad)}});
    }
    if (!m_mapping.isEmpty()) {
        send(QJsonObject{{u"controller"_s, QJsonObject::fromVariantMap(m_mapping)}});
    }
    if (m_warmth > 0) {
        send(QJsonObject{{u"warmth"_s, m_warmth}});
    }
    if (!m_colours.isEmpty()) {
        send(QJsonObject{{u"colours"_s, QJsonObject::fromVariantMap(m_colours)}});
    }
    if (m_restAfter > 0) {
        send(QJsonObject{{u"rest"_s, m_restAfter}});
    }
}

void Desk::setRestAfter(int seconds)
{
    if (seconds != m_restAfter) {
        m_restAfter = seconds;
        m_rest.stop();
        Q_EMIT restAfterChanged();
        send(QJsonObject{{u"rest"_s, seconds}});
    }
}

void Desk::used()
{
    m_lastUsed.start();
    if (m_asleep) {
        send(QJsonObject{{u"screen"_s, true}});
    }
}

void Desk::send(const QJsonValue &order)
{
    if (m_helper.state() == QProcess::NotRunning) {
        return;
    }
    static const QStringList outside{u"activate"_s, u"split"_s, u"fill"_s, u"small"_s, u"go"_s, u"step"_s, u"take"_s, u"paste"_s};
    if (m_front && order.isObject() && outside.contains(order.toObject().constBegin().key())) {
        m_leaving.start();
        Q_EMIT leavingChanged();
    }
    // A single word is allowed too, but QJsonDocument only knows containers.
    auto line = order.isString() ? u"\"%1\""_s.arg(order.toString()).toUtf8()
                                 : QJsonDocument(order.toObject()).toJson(QJsonDocument::Compact);
    m_helper.write(line + '\n');
}

void Desk::read()
{
    m_buffer += m_helper.readAllStandardOutput();
    qsizetype end = 0;
    while ((end = m_buffer.indexOf('\n')) >= 0) {
        const auto line = m_buffer.first(end);
        m_buffer.remove(0, end + 1);
        if (line == "\"handle\"") {
            Q_EMIT handleTouched();
        } else if (line == "\"guide\"") {
            // The helper holds the controller, so it is the only one to notice.
            Q_EMIT Controllers::instance()->used();
            Q_EMIT Controllers::instance()->homePressed();
        } else if (line == "\"refused\"") {
            Q_EMIT arrangeFailed();
        } else {
            take(QJsonDocument::fromJson(line).object());
        }
    }
}

void Desk::take(const QJsonObject &news)
{
    if (news.contains("windows"_L1)) {
        takeWindows(news["windows"_L1].toArray());
    } else if (news.contains("space"_L1)) {
        if (const int space = news["space"_L1].toInt(1); space != m_space) {
            m_space = space;
            Q_EMIT windowsChanged();
        }
        findPair();
    } else if (news.contains("front"_L1)) {
        m_front = news["front"_L1].toBool();
        if (!m_front && m_leaving.isActive()) {
            m_leaving.stop();
            Q_EMIT leavingChanged();
        }
        if (!m_front && m_holding.isActive()) {
            send(u"home"_s);
        }
    } else if (news.contains("look"_L1)) {
        const auto look = news["look"_L1].toObject();
        const int id = look["id"_L1].toInt();
        if (m_programs.contains(id)) {
            m_pictures.insert(QString::number(id), QUrl::fromLocalFile(look["path"_L1].toString()));
            Q_EMIT picturesChanged();
        }
    } else if (news.contains("clip"_L1)) {
        constexpr qsizetype most = 40;
        const auto text = news["clip"_L1].toString();
        Q_EMIT copied(text);
        if (m_keepsClips && !text.isEmpty()) {
            m_clips.removeAll(text);
            m_clips.prepend(text);
            m_clips = m_clips.first(qMin(m_clips.size(), most));
            Q_EMIT clipsChanged();
        }
    } else if (news.contains("notice"_L1)) {
        takeNotice(news["notice"_L1].toObject().toVariantMap());
    } else if (news.contains("keyboard"_L1)) {
        m_keyboard = news["keyboard"_L1].toBool();
        Q_EMIT keyboardChanged();
    } else if (news.contains("bar"_L1)) {
        Q_EMIT barTouched(news["bar"_L1].toString());
    } else if (news.contains("asleep"_L1)) {
        m_asleep = news["asleep"_L1].toBool();
        Q_EMIT asleepChanged(m_asleep);
    } else if (news.contains("idle"_L1)) {
        if (news["idle"_L1].toBool()) {
            const qint64 since = m_lastUsed.isValid() ? m_lastUsed.elapsed() : m_restAfter * 1000LL;
            m_rest.start(int(qMax(0LL, m_restAfter * 1000LL - since)));
        } else {
            m_rest.stop();
        }
    } else if (news.contains("outputs"_L1)) {
        m_outputs = news["outputs"_L1].toArray().toVariantList();
        Q_EMIT outputsChanged();
    } else if (news.contains("picture"_L1)) {
        m_means = news["picture"_L1].toObject().toVariantMap();
        Q_EMIT meansChanged();
    } else if (news.contains("range"_L1)) {
        m_range = news["range"_L1].toObject().toVariantMap();
        Q_EMIT rangeChanged();
    } else if (news.contains("shot"_L1)) {
        const auto shot = news["shot"_L1].toObject();
        const bool ok = shot["ok"_L1].toBool();
        const bool edit = std::exchange(m_editing, false) && ok;
        if (edit) {
            comeUp();
        }
        Q_EMIT pictureTaken(shot["path"_L1].toString(), ok, edit);
    } else if (news.contains("ask"_L1)) {
        m_question = news["ask"_L1].toObject().toVariantMap();
        Q_EMIT questionChanged();
        comeUp();
    } else if (news.contains("asked"_L1)) {
        if (news["asked"_L1]["id"_L1].toInt() == m_question.value(u"id"_s).toInt()) {
            m_question.clear();
            Q_EMIT questionChanged();
            goBack();
        }
    }
}

/// The helper and the window say it, and whoever has not heard about a change
/// yet is wrong. After choosing a program it takes a moment.
bool Desk::isInFront() const
{
    return m_front && QGuiApplication::focusWindow() && !m_leaving.isActive();
}

/// Something that belongs to the interface has to be seen.
void Desk::comeUp()
{
    m_interrupted = isInFront() || m_windows.isEmpty() ? 0 : m_windows.first().toMap().value(u"id"_s).toInt();
    // Changes nothing if it is there already, and neither may know better yet.
    send(u"home"_s);
}

void Desk::goBack()
{
    if (const int back = std::exchange(m_interrupted, 0)) {
        activate(back);
    }
}

void Desk::stay()
{
    m_interrupted = 0;
}

void Desk::Power()
{
    comeUp();
    Q_EMIT powerPressed();
}

void Desk::screenOff()
{
    send(QJsonObject{{u"screen"_s, false}});
}

void Desk::takeWindows(const QJsonArray &windows)
{
    QHash<int, QVariantMap> now;
    for (const auto &one : windows) {
        auto window = one.toObject().toVariantMap();
        const int id = window.value(u"id"_s).toInt();
        if (!m_programs.contains(id)) {
            // The window may be called differently than the program, so what
            // was started last counts first.
            m_programs.insert(id, m_expected.isEmpty() ? window.value(u"app"_s).toString() : m_expected);
            if (!m_expected.isEmpty()) {
                const auto program = m_expected;
                m_expected.clear();
                m_patience.stop();
                Q_EMIT appeared(program);
            }
        }
        window.insert(u"program"_s, m_programs.value(id));
        now.insert(id, window);
    }
    m_programs.removeIf([&now](const auto &it) { return !now.contains(it.key()); });
    if (m_pictures.removeIf([&now](const auto &it) { return !now.contains(it.key().toInt()); }) > 0) {
        Q_EMIT picturesChanged();
    }
    // Keeps the order of use: known ones stay where they are, new ones and
    // the active one go to the front.
    QVariantList sorted;
    for (const auto &known : std::as_const(m_windows)) {
        const int id = known.toMap().value(u"id"_s).toInt();
        if (const auto it = now.constFind(id); it != now.cend()) {
            it->value(u"active"_s).toBool() ? sorted.prepend(*it) : sorted.append(*it);
            now.remove(id);
        }
    }
    for (const auto &fresh : std::as_const(now)) {
        const bool behind = !fresh.value(u"active"_s).toBool() && !sorted.isEmpty()
            && sorted.first().toMap().value(u"active"_s).toBool();
        sorted.insert(behind ? 1 : 0, fresh);
    }
    if (sorted != m_windows) {
        m_windows = sorted;
        Q_EMIT windowsChanged();
    }
    findPair();
}

/// Those two of the space on the screen that have only a part of its width.
void Desk::findPair()
{
    QVariant left;
    QVariant right;
    int share = 50;
    for (const auto &one : std::as_const(m_windows)) {
        const auto window = one.toMap();
        const auto part = window.value(u"part"_s).toList();
        if (part.size() != 2 || window.value(u"space"_s).toInt() != m_space) {
            continue;
        }
        if (part.at(0).toInt() == 0) {
            left = window.value(u"id"_s);
            share = part.at(1).toInt();
        } else {
            right = window.value(u"id"_s);
        }
    }
    const auto pair = left.isValid() && right.isValid() ? QVariantList{left.toInt(), right.toInt()} : QVariantList();
    if (pair != m_pair || share != m_share) {
        m_pair = pair;
        m_share = share;
        Q_EMIT pairChanged();
    }
}

int Desk::spaces() const
{
    int most = m_space;
    for (const auto &window : m_windows) {
        most = qMax(most, window.toMap().value(u"space"_s).toInt());
    }
    return most;
}

void Desk::setGrip(const QVariantMap &grip)
{
    if (grip != m_grip) {
        m_grip = grip;
        Q_EMIT gripChanged();
        send(QJsonObject{{u"handle"_s, QJsonObject::fromVariantMap(grip)}});
    }
}

void Desk::setAlarm(bool alarm)
{
    if (alarm != m_alarm) {
        m_alarm = alarm;
        Q_EMIT alarmChanged();
        send(QJsonObject{{u"alarm"_s, alarm}});
    }
}

void Desk::setLook(const QVariantMap &look)
{
    if (look != m_look) {
        m_look = look;
        Q_EMIT lookChanged();
        send(QJsonObject{{u"look"_s, QJsonObject::fromVariantMap(look)}});
    }
}

void Desk::setValues(const QVariantMap &values)
{
    if (values != m_values) {
        m_values = values;
        Q_EMIT valuesChanged();
        // The helper always wants to know where.
        const auto none = QVariantMap{{u"corner"_s, u"top-left"_s}, {u"readings"_s, QVariantList()}};
        send(QJsonObject{{u"values"_s, QJsonObject::fromVariantMap(values.isEmpty() ? none : values)}});
    }
}

void Desk::setWarmth(int kelvin)
{
    if (kelvin != m_warmth) {
        m_warmth = kelvin;
        Q_EMIT warmthChanged();
        send(QJsonObject{{u"warmth"_s, kelvin > 0 ? QJsonValue(kelvin) : QJsonValue()}});
    }
}

void Desk::setColours(const QVariantMap &colours)
{
    if (colours != m_colours) {
        m_colours = colours;
        Q_EMIT coloursChanged();
        send(QJsonObject{{u"colours"_s, QJsonObject::fromVariantMap(colours)}});
    }
}

void Desk::setRange(const QString &range)
{
    // The helper says when it is written down.
    send(QJsonObject{{u"range"_s, range}});
}

void Desk::setKeyboard(bool shown)
{
    if (shown != m_keyboard) {
        send(QJsonObject{{u"keyboard"_s, shown}});
    }
}

void Desk::setInput(const QVariantMap &input)
{
    if (input != m_input) {
        m_input = input;
        Q_EMIT inputChanged();
        send(QJsonObject{{u"input"_s, QJsonObject::fromVariantMap(input)}});
    }
}

void Desk::setBar(const QVariantMap &bar)
{
    if (bar != m_bar) {
        m_bar = bar;
        Q_EMIT barChanged();
        send(QJsonObject{{u"bar"_s, bar.isEmpty() ? QJsonValue() : QJsonValue(QJsonObject::fromVariantMap(bar))}});
    }
}

void Desk::setPad(const QVariantMap &pad)
{
    if (pad != m_pad) {
        m_pad = pad;
        Q_EMIT padChanged();
        send(QJsonObject{{u"pad"_s, pad.isEmpty() ? QJsonValue() : QJsonValue(QJsonObject::fromVariantMap(pad))}});
    }
}

void Desk::setMapping(const QVariantMap &mapping)
{
    if (mapping != m_mapping) {
        m_mapping = mapping;
        Q_EMIT mappingChanged();
        send(QJsonObject{{u"controller"_s, mapping.isEmpty() ? QJsonValue() : QJsonValue(QJsonObject::fromVariantMap(mapping))}});
    }
}

void Desk::openMenu()
{
    send(u"home"_s);
    Q_EMIT handleTouched();
}

void Desk::arrange(const QString &name, const QVariantMap &wish, bool keep)
{
    auto order = QJsonObject::fromVariantMap(wish);
    order.insert(u"name"_s, name);
    order.insert(u"keep"_s, keep);
    send(QJsonObject{{u"arrange"_s, order}});
}

void Desk::stayInFront(int seconds)
{
    m_holding.setSingleShot(true);
    m_holding.start(seconds * 1000);
}

void Desk::showLevel(const QString &icon, qreal value, const QString &text)
{
    send(QJsonObject{{u"level"_s, QJsonObject{{u"icon"_s, icon}, {u"value"_s, value}, {u"text"_s, text}}}});
}

void Desk::takePicture(bool edit)
{
    m_editing = edit;
    const auto pictures = QStandardPaths::writableLocation(QStandardPaths::PicturesLocation);
    const auto directory = pictures + u'/' + tr("Screenshots");
    QDir().mkpath(directory);
    const auto name = QDateTime::currentDateTime().toString(u"yyyy-MM-dd_HH-mm-ss"_s);
    send(QJsonObject{{u"shot"_s, u"%1/%2.png"_s.arg(directory, name)}});
}

void Desk::takeNotice(QVariantMap notice)
{
    constexpr qsizetype most = 40;
    notice.insert(u"time"_s, QDateTime::currentMSecsSinceEpoch());
    const auto id = notice.value(u"id"_s);
    // A program may change what it has said before.
    m_notices.removeIf([&id](const QVariant &old) { return old.toMap().value(u"id"_s) == id; });
    m_notices.prepend(notice);
    m_notices = m_notices.first(qMin(m_notices.size(), most));
    m_unread = qMin(m_unread + 1, int(m_notices.size()));
    Q_EMIT noticesChanged();
}

void Desk::readNotices()
{
    send(u"hush"_s);
    if (m_unread != 0) {
        m_unread = 0;
        Q_EMIT noticesChanged();
    }
}

void Desk::dropNotice(int id)
{
    m_notices.removeIf([id](const QVariant &old) { return old.toMap().value(u"id"_s).toInt() == id; });
    m_unread = qMin(m_unread, int(m_notices.size()));
    Q_EMIT noticesChanged();
}

void Desk::clearNotices()
{
    m_notices.clear();
    m_unread = 0;
    Q_EMIT noticesChanged();
}

void Desk::Key(const QString &name)
{
    // Those that lead into Pi-Deck.
    static const QStringList inside{u"search"_s, u"files"_s, u"code"_s, u"clipboard"_s, u"signs"_s, u"help"_s, u"settings"_s, u"today"_s, u"spaces"_s};
    if (inside.contains(name)) {
        comeUp();
    }
    Q_EMIT keyPressed(name);
}

void Desk::activate(int window)
{
    send(QJsonObject{{u"activate"_s, window}});
}

bool Desk::resume(const QString &program)
{
    for (const auto &one : std::as_const(m_windows)) {
        const auto window = one.toMap();
        if (window.value(u"program"_s) == program) {
            activate(window.value(u"id"_s).toInt());
            return true;
        }
    }
    return false;
}

void Desk::close(int window)
{
    Q_EMIT closing(window);
    send(QJsonObject{{u"close"_s, window}});
}

void Desk::split(int left, int right, int focus, int share)
{
    send(QJsonObject{{u"split"_s, QJsonObject{{u"left"_s, left}, {u"right"_s, right}, {u"share"_s, share}, {u"focus"_s, focus}}}});
}

void Desk::makeSmall(int window)
{
    send(QJsonObject{{u"small"_s, window}});
}

void Desk::makeRoom(bool clear)
{
    send(QJsonObject{{u"clear"_s, clear}});
}

void Desk::go(int space)
{
    send(QJsonObject{{u"go"_s, space}});
}

void Desk::step(int by, bool along)
{
    send(QJsonObject{{along ? u"take"_s : u"step"_s, by}});
}

void Desk::moveTo(int window, int space)
{
    send(QJsonObject{{u"move"_s, QJsonObject{{u"window"_s, window}, {u"space"_s, space}}}});
}

void Desk::fill(int window)
{
    send(QJsonObject{{u"fill"_s, window}});
}

void Desk::copy(const QString &text)
{
    send(QJsonObject{{u"copy"_s, text}});
}

void Desk::copyPicture(const QString &path)
{
    send(QJsonObject{{u"copy-picture"_s, path}});
}

void Desk::paste(const QString &text, int window, bool terminal, bool typed)
{
    send(QJsonObject{{u"paste"_s, QJsonObject{{u"text"_s, text}, {u"window"_s, window}, {u"terminal"_s, terminal}, {u"typed"_s, typed}}}});
}

void Desk::dropClip(const QString &text)
{
    if (m_clips.removeAll(text) > 0) {
        Q_EMIT clipsChanged();
    }
}

void Desk::clearClips()
{
    m_clips.clear();
    Q_EMIT clipsChanged();
}

void Desk::setKeepsClips(bool keeps)
{
    if (keeps != m_keepsClips) {
        m_keepsClips = keeps;
        if (!keeps) {
            m_clips.clear();
        }
        Q_EMIT clipsChanged();
    }
}

int Desk::takeOrigin()
{
    return std::exchange(m_interrupted, 0);
}

void Desk::expect(const QString &program)
{
    // The user wants to see this one, whatever else is starting.
    m_holding.stop();
    m_expected = program;
    m_patience.start();
}

void Desk::answer(const QString &password)
{
    if (!m_question.isEmpty()) {
        send(QJsonObject{{u"password"_s, QJsonObject{{u"id"_s, m_question.value(u"id"_s).toInt()}, {u"text"_s, password}}}});
    }
}

void Desk::refuse()
{
    if (!m_question.isEmpty()) {
        send(QJsonObject{{u"cancel"_s, m_question.value(u"id"_s).toInt()}});
    }
}

void Desk::Home()
{
    if (isInFront()) {
        Q_EMIT homePressed();
    } else {
        send(u"home"_s);
    }
}

void Desk::logOut()
{
    if (isAlone()) {
        QCoreApplication::quit();
        return;
    }
    // Plasma asks the programs to save their work.
    if (qEnvironmentVariable("XDG_CURRENT_DESKTOP").contains("KDE"_L1)) {
        QDBusConnection::sessionBus().asyncCall(QDBusMessage::createMethodCall(
            u"org.kde.Shutdown"_s, u"/Shutdown"_s, u"org.kde.Shutdown"_s, u"logout"_s));
        return;
    }
    auto message = QDBusMessage::createMethodCall(u"org.freedesktop.login1"_s, u"/org/freedesktop/login1"_s,
                                                  u"org.freedesktop.login1.Manager"_s, u"TerminateSession"_s);
    message << qEnvironmentVariable("XDG_SESSION_ID");
    QDBusConnection::systemBus().asyncCall(message);
}
