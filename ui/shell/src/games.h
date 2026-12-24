// The games of the user: files in folders named after consoles, and programs
// that are games.
#pragma once

#include "consoles.h"

#include <QElapsedTimer>
#include <QHash>
#include <QObject>
#include <QSocketNotifier>
#include <QThreadPool>
#include <QTimer>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>
#include <memory>

class QJSEngine;
class QQmlEngine;

class Games : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Maps with `path`, `title`, `console` (an id), `consoleName`, `cover`,
    /// `seconds` played, `last` time, `favourite`, `profile` and `player`.
    Q_PROPERTY(QVariantList list READ list NOTIFY listChanged)
    /// Consoles that have games, maps with `id` and `name`.
    Q_PROPERTY(QVariantList consoles READ consoles NOTIFY listChanged)
    Q_PROPERTY(bool looking READ looking NOTIFY lookingChanged)
    /// Where to look. Empty means the usual places.
    Q_PROPERTY(QStringList folders READ folders WRITE setFolders NOTIFY foldersChanged)
    /// The folder new games belong into.
    Q_PROPERTY(QString home READ home NOTIFY foldersChanged)
    /// Where it looks, whatever the setting says.
    Q_PROPERTY(QStringList places READ where NOTIFY foldersChanged)
    /// What runs right now, `path`, `title` and `entry`. Empty without a game.
    /// Touch buttons by console, by path of a game, or for all with an empty key.
    /// See `Layout` in crates/pideck-session/src/pad.rs.
    Q_PROPERTY(QVariantMap pads READ pads NOTIFY padsChanged)
    Q_PROPERTY(QVariantMap running READ running NOTIFY runningChanged)
    /// The game stands still, with everything that belongs to it.
    Q_PROPERTY(bool paused READ paused WRITE setPaused NOTIFY pausedChanged)

public:
    static Games *create(QQmlEngine *, QJSEngine *);
    ~Games() override;
    QVariantList list() const { return m_list; }
    QVariantList consoles() const { return m_consoles; }
    bool looking() const { return m_looking; }
    QStringList folders() const { return m_folders; }
    QStringList where() const;
    void setFolders(const QStringList &folders);
    QString home() const;
    QVariantMap running() const { return m_running; }
    bool paused() const { return m_paused; }
    void setPaused(bool paused);
    QVariantMap pads() const { return m_pads; }
    /// An empty layout brings the usual one back.
    Q_INVOKABLE void setPad(const QString &key, const QVariantMap &layout);

    Q_INVOKABLE void refresh();
    /// The answer is `started`, `missing` or `failed`.
    Q_INVOKABLE void start(const QString &path);
    /// `profile`, `player`, `pad` or `favourite` of one game.
    Q_INVOKABLE void set(const QString &path, const QString &key, const QVariant &value);
    /// Players that could be used, maps with `id` and `name`.
    Q_INVOKABLE QVariantList playersFor(const QString &console) const;
    /// Makes the folder for games with one for each of the usual consoles.
    Q_INVOKABLE void makeFolders();

    struct Found
    {
        QString path;
        QString title;
        QString console;
        QString cover;
        /// A wide picture for the start page.
        QString scene = {};
        /// The cover is only the small picture out of the game itself.
        bool stopgap = false;
    };
    /// Everything below these folders. `covers` is where pictures out of games
    /// go, `fetched` where covers from the network are.
    static QList<Found> scan(const QStringList &folders, const QString &covers, const QString &fetched = {});
    const QList<Found> &found() const { return m_found; }
    /// For covers from the network.
    static QString coverFolder();
    void setCover(const QString &path, const QString &file);
    /// A readable title out of the name of a file.
    static QString tidy(const QString &name);
    static consoles::Place place();
    /// A process and everything it has started.
    static QList<qint64> family(qint64 process);

    /// Starts something that counts as a game, also from somewhere else.
    bool run(const consoles::Launch &launch, const QVariantMap &game, const QString &directory);

Q_SIGNALS:
    void listChanged();
    void lookingChanged();
    void foldersChanged();
    void padsChanged();
    void runningChanged();
    void pausedChanged();
    void started(const QVariantMap &game, const QString &entry);
    void finished(const QVariantMap &game, int seconds);
    /// Nothing can play it. `player` could be installed.
    void missing(const QVariantMap &game, const QString &player, const QStringList &cores);
    void failed(const QString &title);

private:
    explicit Games(QObject *parent);
    void show();
    QVariantMap find(const QString &path) const;
    void watch(qint64 pid, const QVariantMap &game);
    void count();
    void save();
    static QString memoryFile();
    static QString padFile();
    /// Processes that stand still, in case the interface ends before them.
    static QString pausedFile();
    static void hold(qint64 process, bool still);

    QList<Found> m_found;
    QVariantList m_list;
    QVariantList m_consoles;
    QStringList m_folders;
    bool m_looking = false;
    bool m_again = false;
    /// What the user has set and played, by path.
    QVariantMap m_memory;
    QVariantMap m_running;
    QVariantMap m_pads;
    std::unique_ptr<QSocketNotifier> m_end;
    int m_process = -1;
    qint64 m_pid = 0;
    bool m_paused = false;
    QElapsedTimer m_time;
    QTimer m_minute;
    int m_counted = 0;
    /// Seconds since it was started, without the pauses.
    int m_played = 0;
    QThreadPool m_worker;
    /// Apart from the other, which may wait for a NAS.
    QThreadPool m_signals;
};
