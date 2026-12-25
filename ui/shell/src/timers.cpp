#include "timers.h"

#include "session.h"

#include <QCoreApplication>
#include <QDateTime>
#include <QDir>
#include <QFile>
#include <QJSEngine>
#include <QSettings>
#include <QStandardPaths>
#include <algorithm>

using namespace Qt::StringLiterals;

namespace {

constexpr qint64 minute = 60'000;
/// A timer that ended while nobody was running this is not worth a sound any
/// more after that long.
constexpr qint64 late = 10 * minute;

qint64 now()
{
    return QDateTime::currentMSecsSinceEpoch();
}

QString file()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + u"/pideck/timers.ini"_s;
}

} // namespace

Timers *Timers::create(QQmlEngine *, QJSEngine *)
{
    static auto *timers = new Timers(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(timers, QJSEngine::CppOwnership);
    return timers;
}

Timers::Timers(QObject *parent)
    : QObject(parent)
{
    m_next.setSingleShot(true);
    connect(&m_next, &QTimer::timeout, this, &Timers::look);
    m_enough.setSingleShot(true);
    m_enough.setInterval(2 * minute);
    connect(&m_enough, &QTimer::timeout, this, [this] { hush(); });
    connect(&m_player, &QProcess::finished, this, [this] {
        if (!m_ringing.isEmpty()) {
            QTimer::singleShot(600, this, &Timers::play);
        }
    });
    load();
    plan();
}

Timers::~Timers()
{
    m_player.disconnect(this);
    if (m_player.state() != QProcess::NotRunning) {
        m_player.kill();
        m_player.waitForFinished(200);
    }
}

QVariantList Timers::list() const
{
    QVariantList list;
    for (const auto &one : m_list) {
        list << QVariantMap{{u"id"_s, one.id}, {u"label"_s, one.label}, {u"total"_s, one.total}, {u"ends"_s, qreal(one.ends)}};
    }
    return list;
}

qint64 Timers::nextRing(const QVariantMap &alarm, qint64 now)
{
    const auto time = QTime::fromString(alarm.value(u"time"_s).toString(), u"hh:mm"_s);
    if (!alarm.value(u"on"_s).toBool() || !time.isValid()) {
        return 0;
    }
    const auto days = alarm.value(u"days"_s).toList();
    const auto from = QDateTime::fromMSecsSinceEpoch(now);
    for (int i = 0; i < 8; ++i) {
        const auto day = from.date().addDays(i);
        const QDateTime then(day, time);
        const bool wanted = days.isEmpty() || std::ranges::any_of(days, [&](const auto &d) { return d.toInt() == day.dayOfWeek(); });
        if (wanted && then > from) {
            return then.toMSecsSinceEpoch();
        }
    }
    return 0;
}

void Timers::setAlarm(const QVariantMap &alarm)
{
    if (alarm != m_alarm) {
        m_alarm = alarm;
        m_alarmAt = nextRing(m_alarm, now());
        save();
        plan();
        Q_EMIT changed();
    }
}

void Timers::start(int seconds, const QString &label)
{
    if (seconds <= 0) {
        return;
    }
    m_list << One{++m_last, label, seconds, now() + seconds * 1000LL};
    save();
    plan();
    Q_EMIT changed();
}

void Timers::prolong(int id, int seconds)
{
    for (auto &one : m_list) {
        if (one.id == id) {
            one.ends = qMax(now() + 1000, one.ends + seconds * 1000LL);
            one.total = qMax(1, one.total + seconds);
        }
    }
    save();
    plan();
    Q_EMIT changed();
}

void Timers::stop(int id)
{
    m_list.removeIf([id](const One &one) { return one.id == id; });
    save();
    plan();
    Q_EMIT changed();
}

void Timers::switchOffIn(int minutes)
{
    m_offAt = minutes > 0 ? now() + minutes * minute : 0;
    m_warned = false;
    plan();
    Q_EMIT changed();
}

/// Waits for whatever comes first. The clock may be set meanwhile, so it never
/// waits for longer than a minute.
void Timers::plan()
{
    std::ranges::sort(m_list, {}, &One::ends);
    qint64 next = 0;
    const auto consider = [&next](qint64 then) {
        if (then > 0 && (next == 0 || then < next)) {
            next = then;
        }
    };
    consider(m_list.isEmpty() ? 0 : m_list.first().ends);
    consider(m_alarmAt);
    consider(m_offAt == 0 || m_warned ? m_offAt : m_offAt - minute);
    if (next == 0) {
        m_next.stop();
        return;
    }
    m_next.start(int(qBound(qint64(0), next - now(), minute)));
}

void Timers::look()
{
    const auto current = now();
    bool something = false;
    while (!m_list.isEmpty() && m_list.first().ends <= current) {
        const auto one = m_list.takeFirst();
        something = true;
        if (current - one.ends < late) {
            ring(u"timer"_s, one.label);
        }
    }
    if (m_alarmAt > 0 && m_alarmAt <= current) {
        something = true;
        if (current - m_alarmAt < late) {
            ring(u"alarm"_s, m_alarm.value(u"time"_s).toString());
        }
        // Without days it was meant for once.
        if (m_alarm.value(u"days"_s).toList().isEmpty()) {
            m_alarm.insert(u"on"_s, false);
        }
        m_alarmAt = nextRing(m_alarm, current);
    }
    if (m_offAt > 0 && current >= m_offAt) {
        m_offAt = 0;
        something = true;
        Q_EMIT offNow();
    } else if (m_offAt > 0 && !m_warned && current >= m_offAt - minute) {
        m_warned = true;
        Q_EMIT offSoon();
    }
    if (something) {
        save();
        Q_EMIT changed();
    }
    plan();
}

void Timers::ring(const QString &kind, const QString &label)
{
    m_ringing = {{u"kind"_s, kind}, {u"label"_s, label}};
    m_enough.start();
    Q_EMIT ringingChanged();
    play();
}

void Timers::hush(int again)
{
    if (m_ringing.isEmpty()) {
        return;
    }
    const auto label = m_ringing.value(u"label"_s).toString();
    m_ringing.clear();
    m_enough.stop();
    m_player.terminate();
    Q_EMIT ringingChanged();
    if (again > 0) {
        start(again * 60, label);
    }
}

void Timers::play()
{
    if (m_ringing.isEmpty() || Session::isSimulated() || m_player.state() != QProcess::NotRunning) {
        return;
    }
    // Programs that play sounds only know real files.
    const auto dir = QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation) + u"/pideck"_s;
    const auto sound = dir + u"/chime.wav"_s;
    if (!QFile::exists(sound)) {
        QDir().mkpath(dir);
        QFile::copy(u":/sounds/chime.wav"_s, sound);
        QFile::setPermissions(sound, QFile::ReadOwner | QFile::WriteOwner);
    }
    for (const auto &player : {u"pw-play"_s, u"paplay"_s, u"aplay"_s}) {
        if (!QStandardPaths::findExecutable(player).isEmpty()) {
            m_player.start(player, {sound});
            return;
        }
    }
}

void Timers::load()
{
    const QSettings settings(file(), QSettings::IniFormat);
    const auto lines = settings.value(u"timers"_s).toStringList();
    for (const auto &line : lines) {
        // End, length and name.
        const auto ends = line.section(u' ', 0, 0).toLongLong();
        const int total = line.section(u' ', 1, 1).toInt();
        if (ends > 0 && total > 0) {
            m_list << One{++m_last, line.section(u' ', 2), total, ends};
        }
    }
    QVariantList days;
    const auto known = settings.value(u"alarm-days"_s).toString();
    for (const auto day : known) {
        if (day >= u'1' && day <= u'7') {
            days << day.digitValue();
        }
    }
    m_alarm = {{u"on"_s, settings.value(u"alarm-on"_s, false).toBool()}, {u"time"_s, settings.value(u"alarm-time"_s, u"07:00"_s).toString()}, {u"days"_s, days}};
    m_alarmAt = nextRing(m_alarm, now());
}

void Timers::save() const
{
    QStringList lines;
    for (const auto &one : m_list) {
        lines << u"%1 %2 %3"_s.arg(one.ends).arg(one.total).arg(one.label.simplified());
    }
    QString days;
    const auto list = m_alarm.value(u"days"_s).toList();
    for (const auto &day : list) {
        days += QString::number(day.toInt());
    }
    QSettings settings(file(), QSettings::IniFormat);
    settings.setValue(u"timers"_s, lines);
    settings.setValue(u"alarm-on"_s, m_alarm.value(u"on"_s));
    settings.setValue(u"alarm-time"_s, m_alarm.value(u"time"_s));
    settings.setValue(u"alarm-days"_s, days);
}
