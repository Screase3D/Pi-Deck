// Fetches covers for games from the server that RetroArch uses as well.
#pragma once

#include "games.h"

#include <QNetworkAccessManager>
#include <QObject>
#include <QPointer>
#include <QSet>
#include <QThreadPool>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QNetworkReply;
class QQmlEngine;

class Covers : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Looks for new games by itself. The server learns their names, so the user
    /// decides.
    Q_PROPERTY(bool on READ on WRITE setOn NOTIFY onChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY changed)
    /// Games it could look for that have no cover yet.
    Q_PROPERTY(int missing READ missing NOTIFY changed)
    /// Games with a cover, wherever it is from.
    Q_PROPERTY(int there READ there NOTIFY changed)

public:
    static Covers *create(QQmlEngine *, QJSEngine *);
    ~Covers() override;
    bool on() const { return m_on; }
    void setOn(bool on);
    bool busy() const { return m_busy; }
    int missing() const { return m_missing; }
    int there() const { return m_there; }
    /// Once more, also for those nothing was found for.
    Q_INVOKABLE void again();

    /// Names to try for a file, the best first.
    static QStringList names(const QString &file, const QString &title);
    /// Where a cover is kept.
    static QString place(const QString &folder, const Games::Found &game);

Q_SIGNALS:
    void onChanged();
    void changed();
    /// The search is over, `found` new ones. `offline` if the server did not answer.
    void finished(int found, bool offline);

private:
    explicit Covers(QObject *parent);
    void count();
    void next();
    void request();
    void done(bool offline);

    struct Search
    {
        Games::Found game;
        QStringList urls;
    };
    bool m_on = false;
    /// What was not found before has been read.
    bool m_known = false;
    bool m_busy = false;
    int m_missing = 0;
    int m_there = 0;
    int m_found = 0;
    QList<Search> m_queue;
    /// Paths nothing was found for.
    QSet<QString> m_vain;
    QNetworkAccessManager m_network;
    QPointer<QNetworkReply> m_reply;
    QThreadPool m_worker;
};
