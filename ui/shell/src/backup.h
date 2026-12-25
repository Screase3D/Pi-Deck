// Keeps saved games, projects and documents a second time, on a NAS or a USB
// drive. Every backup is an ordinary archive that any computer can open.
#pragma once

#include <QDateTime>
#include <QObject>
#include <QStringList>
#include <QThreadPool>
#include <QTimer>
#include <QVariantList>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>
#include <atomic>
#include <functional>

class QJSEngine;
class QQmlEngine;

class Backup : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// The folder on the other device, empty if there is none yet.
    Q_PROPERTY(QString target READ target WRITE setTarget NOTIFY settingsChanged)
    /// Some of `games`, `projects`, `documents` and `pictures`. The settings of
    /// Pi-Deck are always there too, as `deck`.
    Q_PROPERTY(QStringList parts READ parts WRITE setParts NOTIFY settingsChanged)
    Q_PROPERTY(bool daily READ daily WRITE setDaily NOTIFY settingsChanged)
    /// Where games and projects are, from their own settings.
    Q_PROPERTY(QStringList gameFolders MEMBER m_gameFolders NOTIFY settingsChanged)
    Q_PROPERTY(QStringList projectFolders MEMBER m_projectFolders NOTIFY settingsChanged)
    /// Nothing starts by itself now, for example because a game runs.
    Q_PROPERTY(bool held MEMBER m_held NOTIFY settingsChanged)

    /// Programs of the catalogue that are installed, they go on the label.
    Q_PROPERTY(QStringList apps MEMBER m_apps NOTIFY settingsChanged)
    /// Those from the backup that was brought back last. Older backups only
    /// know the names of their packages.
    Q_PROPERTY(QStringList oldApps READ oldApps NOTIFY stateChanged)

    /// The newest first: maps with `path`, `time`, `size`, `parts` and `apps`.
    Q_PROPERTY(QVariantList list READ list NOTIFY listChanged)
    /// Whether the target can be reached, empty while nobody knows: `yes`,
    /// `no`, or `same` if it lies on the disk of the deck itself.
    Q_PROPERTY(QString reachable READ reachable NOTIFY listChanged)
    /// `save`, `check` or `restore`, empty if nothing happens.
    Q_PROPERTY(QString state READ state NOTIFY stateChanged)
    /// 0 to 1.
    Q_PROPERTY(qreal progress READ progress NOTIFY stateChanged)

public:
    static Backup *create(QQmlEngine *, QJSEngine *);
    ~Backup() override;
    QString target() const { return m_target; }
    void setTarget(const QString &target);
    QStringList parts() const { return m_parts; }
    void setParts(const QStringList &parts);
    bool daily() const { return m_daily; }
    void setDaily(bool daily);
    QVariantList list() const { return m_list; }
    QStringList oldApps() const { return m_oldApps; }
    QString reachable() const { return m_reachable; }
    QString state() const { return m_state; }
    qreal progress() const { return m_progress; }

    Q_INVOKABLE void refresh();
    Q_INVOKABLE void save();
    Q_INVOKABLE void stop();
    /// Brings some parts back. What is replaced is kept, see `before`.
    Q_INVOKABLE void restore(const QString &path, const QStringList &parts);

    /// What belongs to each part, relative to `home`.
    static QVariantMap collect(const QString &home, const QStringList &parts, const QStringList &gameFolders, const QStringList &projectFolders);
    using Tell = std::function<bool(const QString &state, qreal progress)>;
    /// Writes and reads it back. Returns what went wrong, or nothing. `tell`
    /// returns whether to go on.
    static QString write(const QString &home, const QString &target, const QVariantMap &parts, const QDateTime &time, const Tell &tell,
                         const QStringList &apps = {});
    static QVariantList read(const QString &target);
    /// Files that were there before go to `before`.
    static QString bringBack(const QString &path, const QString &home, const QStringList &parts, const QString &before, const Tell &tell);
    /// Which ones can go: the last ten stay, and one for every month.
    static QStringList spare(const QVariantList &list);

Q_SIGNALS:
    void settingsChanged();
    void listChanged();
    void stateChanged();
    /// `what` is `save` or `restore`. `before` is where replaced files are.
    void finished(const QString &what, const QString &before, bool quietly);
    /// `quietly` if it began by itself.
    void failed(const QString &reason, bool quietly);

private:
    explicit Backup(QObject *parent);
    void begin(bool quietly);
    void show(const QString &state, qreal progress);
    void look();

    QThreadPool m_worker;
    QString m_target;
    QStringList m_apps;
    QStringList m_oldApps;
    QStringList m_parts{QStringLiteral("games"), QStringLiteral("projects"), QStringLiteral("documents")};
    bool m_daily = false;
    bool m_held = false;
    QStringList m_gameFolders;
    QStringList m_projectFolders;
    QVariantList m_list;
    QString m_reachable;
    QString m_state;
    qreal m_progress = 0;
    std::atomic<bool> m_stopped = false;
    QTimer m_clock;
    QDateTime m_tried;
};
