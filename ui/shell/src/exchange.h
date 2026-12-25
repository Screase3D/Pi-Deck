// Files and texts between the deck and a phone or computer in the same
// network, see door.h for the part that talks to the browser.
#pragma once

#include <QHostAddress>
#include <QObject>
#include <QStringList>
#include <QThread>
#include <QTimer>
#include <QVariantList>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

class Door;
class QJSEngine;
class QQmlEngine;

class Exchange : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(bool running READ running NOTIFY runningChanged)
    /// What somebody can type into a browser, such as `192.168.1.20:8475`.
    Q_PROPERTY(QString address READ address NOTIFY runningChanged)
    /// The address with the key in it, for the code on the screen.
    Q_PROPERTY(QString link READ link NOTIFY runningChanged)
    /// Needed by whoever types the address. Empty after too many wrong ones.
    Q_PROPERTY(QString pin READ pin NOTIFY runningChanged)
    /// Somebody was there since it was switched on.
    Q_PROPERTY(bool visited READ visited NOTIFY visitedChanged)
    /// `name`, `done` and `total` of what arrives right now.
    Q_PROPERTY(QVariantMap current READ current NOTIFY currentChanged)
    /// The latest first: maps with `name`, `path`, `place` (`games`, `pictures`,
    /// `music`, `videos`, `documents` or `downloads`) and `console`.
    Q_PROPERTY(QVariantList received READ received NOTIFY receivedChanged)
    /// The tunnel that carries off the answers to the phone, empty if they find
    /// their way.
    Q_PROPERTY(QString detour READ detour NOTIFY detourChanged)
    /// Files the phone may fetch: maps with `name`, `path` and `size`.
    Q_PROPERTY(QVariantList offers READ offers NOTIFY offersChanged)
    /// Where games go.
    Q_PROPERTY(QString games READ games WRITE setGames NOTIFY gamesChanged)
    /// Nothing is sorted, everything goes to the downloads.
    Q_PROPERTY(bool plain READ plain WRITE setPlain NOTIFY plainChanged)

public:
    static Exchange *create(QQmlEngine *, QJSEngine *);
    ~Exchange() override;
    bool running() const { return m_port > 0; }
    QString address() const { return m_address; }
    QString link() const { return m_link; }
    QString pin() const { return m_pin; }
    bool visited() const { return m_visited; }
    QString detour() const { return m_detour; }
    QVariantMap current() const { return m_current; }
    QVariantList received() const { return m_received; }
    QVariantList offers() const { return m_offers; }
    QString games() const { return m_games; }
    void setGames(const QString &games);
    bool plain() const { return m_plain; }
    void setPlain(bool plain);

    Q_INVOKABLE void start();
    Q_INVOKABLE void stop();
    /// Finds out about `detour` again.
    Q_INVOKABLE void look();
    Q_INVOKABLE void offer(const QStringList &paths);
    Q_INVOKABLE void withdraw(const QString &path);

    struct Place
    {
        QString kind;
        QString console;
        QString folder;
    };
    /// Where a file belongs. `path` is where it lies now.
    static Place placeOf(const QString &name, const QString &path, const QString &games, bool plain);
    /// `name`, or `name (2)` if that is taken.
    static QString freeName(const QString &folder, const QString &name);
    /// The address others in the network reach the deck at, may be empty.
    static QString ownAddress();
    /// The interface others in the network of `address` get their answers from,
    /// if it is a tunnel. `address` belongs to this deck.
    static QString tunnelTo(const QHostAddress &address, int prefix);

Q_SIGNALS:
    void runningChanged();
    void visitedChanged();
    void detourChanged();
    void currentChanged();
    void receivedChanged();
    void offersChanged();
    void gamesChanged();
    void plainChanged();
    void arrived(const QString &name, const QString &place, const QString &system);
    void broken(const QString &name);
    void text(const QString &text);
    /// `network` or `port`.
    void failed(const QString &reason);

private:
    explicit Exchange(QObject *parent);
    void sort(const QString &name, const QString &path);
    void tellDoor();

    QThread m_thread;
    Door *m_door = nullptr;
    int m_port = 0;
    QString m_address;
    QString m_link;
    QString m_pin;
    QByteArray m_key;
    bool m_visited = false;
    QString m_detour;
    QVariantMap m_current;
    QVariantList m_received;
    QVariantList m_offers;
    QString m_games;
    bool m_plain = false;
    /// Closes the door when nobody comes any more.
    QTimer m_quiet;
};
