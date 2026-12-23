// Games and programs that run on another computer and only show up here.
// Moonlight does the work. Pi-Deck reads which computers it knows, sees
// whether they are awake, wakes them and starts Moonlight with the wishes of
// the user.
#pragma once

#include <QElapsedTimer>
#include <QFileSystemWatcher>
#include <QHash>
#include <QNetworkAccessManager>
#include <QObject>
#include <QStringList>
#include <QTimer>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

/// Where Moonlight is and where it keeps its things.
struct Moonlight
{
    QString program;
    QStringList before;
    QString settings;
    QString covers;
    /// Entry in the list of programs.
    QString entry;

    bool ok() const { return !program.isEmpty(); }
};

class Streams : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(bool installed READ installed NOTIFY hostsChanged)
    /// Entry of Moonlight in the list of programs.
    Q_PROPERTY(QString entry READ entry NOTIFY hostsChanged)
    /// Computers that are paired: maps with `id`, `name`, `state` (`on`, `off`
    /// or empty while nobody knows), `wakes` (whether it can be woken),
    /// `running` (name of what runs there), and `apps` with `id`, `name` and
    /// `cover`.
    Q_PROPERTY(QVariantList hosts READ hosts NOTIFY hostsChanged)
    /// Somebody wants to see how they are.
    Q_PROPERTY(bool watched READ watched WRITE setWatched NOTIFY watchedChanged)
    /// `host` and `app` of a computer that is waking up right now.
    Q_PROPERTY(QVariantMap waking READ waking NOTIFY wakingChanged)
    /// `size` (`720`, `1080` or `1024x600`), `fps`, `rate` in Mbit/s and
    /// `codec` (`auto`, `HEVC` or `H.264`).
    Q_PROPERTY(QVariantMap wishes READ wishes WRITE setWishes NOTIFY wishesChanged)

public:
    static Streams *create(QQmlEngine *, QJSEngine *);
    bool installed() const { return m_installed; }
    QString entry() const { return m_moonlight.entry; }
    QVariantList hosts() const { return m_hosts; }
    bool watched() const { return m_watched; }
    void setWatched(bool watched);
    QVariantMap waking() const { return m_waking; }
    QVariantMap wishes() const { return m_wishes; }
    void setWishes(const QVariantMap &wishes);

    Q_INVOKABLE void refresh();
    /// Wakes the computer if needed and starts the app there.
    Q_INVOKABLE void start(const QString &host, const QString &app);
    Q_INVOKABLE void cancel();
    /// Ends what runs on the computer.
    Q_INVOKABLE void quit(const QString &host);

    /// Computers and their apps from the settings of Moonlight, together with
    /// `addresses` and `mac`.
    static QVariantList read(const QString &settings, const QString &covers);
    static QStringList arguments(const QString &host, const QString &app, const QVariantMap &wishes);
    /// What wakes a computer, empty for a useless address.
    static QByteArray magicPacket(const QByteArray &mac);
    /// `state` and `running` (id of an app) from the answer of a computer.
    static QVariantMap parse(const QByteArray &answer);

Q_SIGNALS:
    void hostsChanged();
    void watchedChanged();
    void wakingChanged();
    void wishesChanged();
    /// It did not wake up in time.
    void unreachable(const QString &name);
    void failed(const QString &name);

private:
    explicit Streams(QObject *parent);
    static Moonlight find();
    void take(const Moonlight &moonlight, const QVariantList &hosts);
    void ask();
    void answered(const QString &host, const QVariantMap &answer);
    void show();
    void wake(const QVariantMap &host);
    void run(const QVariantMap &host, const QString &app);

    Moonlight m_moonlight;
    bool m_installed = false;
    /// As read, without what changes all the time.
    QVariantList m_known;
    QVariantList m_hosts;
    QHash<QString, QVariantMap> m_states;
    QHash<QString, int> m_silent;
    QNetworkAccessManager m_network;
    QFileSystemWatcher m_watcher;
    QTimer m_again;
    QTimer m_late;
    bool m_watched = false;
    QVariantMap m_waking;
    QElapsedTimer m_since;
    QVariantMap m_wishes;
};
