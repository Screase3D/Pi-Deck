// The part of the self test that happens in the session of the user. The daemon
// does the rest, and some questions only the user can answer.
#pragma once

#include <QObject>
#include <QPointer>
#include <QQmlEngine>
#include <QQuickWindow>
#include <QVariantMap>

class Exam : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON

public:
    static Exam *create(QQmlEngine *, QJSEngine *);

    /// `load`, `gamepad`, `picture`, `sound` or `camera`. The answer is
    /// `answered`, with the outcome `ask` if the user has to tell.
    Q_INVOKABLE void run(const QString &id);
    /// What draws this window, the answer is `answered` for `graphics` with
    /// the name as facts.
    Q_INVOKABLE void askRenderer(QQuickWindow *window);
    /// Writes the report with everything about the hardware. Rows are maps with
    /// `title`, `result` and `facts`. The answer is `reported`.
    Q_INVOKABLE void report(const QVariantList &rows);

    /// What a process needs, from its files in /proc.
    struct Load
    {
        QString name;
        /// Megabytes nobody else uses, and percent of one core since its start.
        int memory = 0;
        qreal cpu = 0;
    };
    static Load load(const QByteArray &stat, const QByteArray &status, qreal uptime, long ticks);
    static QVariantMap judge(const QList<Load> &all);
    /// Names from /proc/bus/input/devices.
    static QStringList inputs(const QByteArray &devices);
    /// Two tones, first on the left, then on the right, then on both.
    static QByteArray tones();
    static QString table(const QVariantList &rows, const QString &heading, const QString &facts);

Q_SIGNALS:
    /// `id`, `outcome`, `reason`, `facts` and maybe a `picture`.
    void answered(const QVariantMap &answer);
    /// `path` is empty if it could not be written.
    void reported(const QString &path, const QString &text);

private:
    explicit Exam(QObject *parent);
    void tell(const QVariantMap &answer);
};
