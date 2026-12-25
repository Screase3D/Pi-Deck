// Timers, an alarm clock and switching off later. They go on when the
// interface starts again, but only while the deck is switched on.
#pragma once

#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QVariantList>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Timers : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Maps with `id`, `label`, `total` in seconds and `ends` in milliseconds
    /// since 1970, the next one first.
    Q_PROPERTY(QVariantList list READ list NOTIFY changed)
    /// `on`, `time` as `07:00` and `days` from 1 for Monday, all of them if
    /// empty.
    Q_PROPERTY(QVariantMap alarm READ alarm WRITE setAlarm NOTIFY changed)
    /// When the alarm rings next, 0 if it is off.
    Q_PROPERTY(qreal alarmAt READ alarmAt NOTIFY changed)
    /// When the deck switches itself off, 0 for never.
    Q_PROPERTY(qreal offAt READ offAt NOTIFY changed)
    /// `label` and `kind` (`timer` or `alarm`) of what rings, empty otherwise.
    Q_PROPERTY(QVariantMap ringing READ ringing NOTIFY ringingChanged)

public:
    static Timers *create(QQmlEngine *, QJSEngine *);
    ~Timers() override;

    QVariantList list() const;
    QVariantMap alarm() const { return m_alarm; }
    void setAlarm(const QVariantMap &alarm);
    qreal alarmAt() const { return qreal(m_alarmAt); }
    qreal offAt() const { return qreal(m_offAt); }
    QVariantMap ringing() const { return m_ringing; }

    Q_INVOKABLE void start(int seconds, const QString &label);
    Q_INVOKABLE void prolong(int id, int seconds);
    Q_INVOKABLE void stop(int id);
    /// Ends the sound. With `again` it comes back after so many minutes.
    Q_INVOKABLE void hush(int again = 0);
    /// 0 to stay on.
    Q_INVOKABLE void switchOffIn(int minutes);

    /// The next time an alarm rings after `now`, both in milliseconds.
    static qint64 nextRing(const QVariantMap &alarm, qint64 now);

Q_SIGNALS:
    void changed();
    void ringingChanged();
    /// A minute is left.
    void offSoon();
    void offNow();

private:
    struct One
    {
        int id;
        QString label;
        int total;
        qint64 ends;
    };

    explicit Timers(QObject *parent);
    void load();
    void save() const;
    void plan();
    void look();
    void ring(const QString &kind, const QString &label);
    void play();

    QList<One> m_list;
    int m_last = 0;
    QVariantMap m_alarm;
    qint64 m_alarmAt = 0;
    qint64 m_offAt = 0;
    bool m_warned = false;
    QVariantMap m_ringing;
    QTimer m_next;
    /// Nobody is there.
    QTimer m_enough;
    QProcess m_player;
};
