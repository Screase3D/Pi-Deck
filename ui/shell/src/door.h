// A small web server for one purpose: files and texts between the deck and a
// phone in the same network. It lives in a thread of its own and only while
// the user wants it.
#pragma once

#include <QElapsedTimer>
#include <QFile>
#include <QHash>
#include <QHostAddress>
#include <QObject>
#include <QStringList>
#include <QTcpServer>
#include <QTimer>
#include <memory>
#include <optional>

class QTcpSocket;

/// What a browser asks for.
struct Request
{
    QByteArray method;
    /// Without the question mark and what follows, still encoded.
    QByteArray path;
    /// Names in small letters.
    QHash<QByteArray, QByteArray> headers;
    /// -1 if there is none.
    qint64 length = -1;

    /// Nothing if it makes no sense.
    static std::optional<Request> parse(const QByteArray &head);
    QByteArray cookie(const QByteArray &name) const;
};

class Door : public QObject
{
    Q_OBJECT

public:
    /// `folder` takes what arrives until it is sorted.
    explicit Door(const QString &folder, QObject *parent = nullptr);
    ~Door() override;

    /// A plain name out of what a browser sends, never a path. Empty if there
    /// is nothing left of it.
    static QString cleaned(const QByteArray &encoded);
    /// Only addresses of the own network may come in.
    static bool isNear(const QHostAddress &address);

public Q_SLOTS:
    /// `port` 0 for any. The answer is `opened`.
    void open(int port, const QByteArray &key, const QString &pin);
    void close();
    /// Files the phone may fetch.
    void offer(const QStringList &paths);

Q_SIGNALS:
    /// 0 if it did not work.
    void opened(int port);
    /// Somebody is inside.
    void entered();
    /// Too many wrong numbers, only the code still works.
    void locked();
    void progressed(const QString &name, qint64 done, qint64 total);
    void arrived(const QString &name, const QString &path);
    void broken(const QString &name);
    void said(const QString &text);
    void used();

private:
    struct Visit
    {
        QByteArray head;
        std::optional<Request> request;
        std::unique_ptr<QFile> file;
        QString name;
        qint64 left = 0;
        QByteArray body;
        QElapsedTimer told;
        bool over = false;
    };

    void welcome();
    void listen(QTcpSocket *socket);
    void begin(QTcpSocket *socket, Visit &visit);
    void feed(QTcpSocket *socket, Visit &visit, const QByteArray &data);
    void finish(QTcpSocket *socket, Visit &visit);
    void answer(QTcpSocket *socket, int status, const QByteArray &type, const QByteArray &body, const QByteArray &more = {});
    void send(QTcpSocket *socket, const QString &path);
    void drop(QTcpSocket *socket);
    bool knows(const Request &request) const;

    QTcpServer *m_server;
    QHash<QTcpSocket *, std::shared_ptr<Visit>> m_visits;
    QString m_folder;
    QByteArray m_key;
    QString m_pin;
    int m_wrong = 0;
    QStringList m_offers;
};
