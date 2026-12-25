#include "door.h"

#include <QCryptographicHash>
#include <QDir>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QStorageInfo>
#include <QTcpSocket>
#include <QUrl>
#include <QUuid>

using namespace Qt::StringLiterals;

namespace {

constexpr qsizetype longestHead = 16 * 1024;
constexpr qint64 longestText = 100'000;
constexpr int attempts = 5;
constexpr int visitors = 24;
/// The SSD always keeps this much room.
constexpr qint64 spare = 500LL << 20;

QByteArray reason(int status)
{
    switch (status) {
    case 200: return "OK";
    case 303: return "See Other";
    case 400: return "Bad Request";
    case 403: return "Forbidden";
    case 404: return "Not Found";
    case 405: return "Method Not Allowed";
    case 411: return "Length Required";
    case 413: return "Content Too Large";
    case 507: return "Insufficient Storage";
    }
    return "Error";
}

QByteArray resource(const QString &name)
{
    QFile file(u":/web/"_s + name);
    return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
}

/// Takes the same time whether the first or the last letter is wrong.
bool same(const QByteArray &a, const QByteArray &b)
{
    return QCryptographicHash::hash(a, QCryptographicHash::Sha256) == QCryptographicHash::hash(b, QCryptographicHash::Sha256);
}

} // namespace

std::optional<Request> Request::parse(const QByteArray &head)
{
    const auto lines = head.split('\n');
    const auto first = lines.value(0).trimmed().split(' ');
    if (first.size() != 3 || !first[2].startsWith("HTTP/1.") || !first[1].startsWith('/')) {
        return {};
    }
    Request request;
    request.method = first[0];
    request.path = first[1].left(first[1].indexOf('?') < 0 ? first[1].size() : first[1].indexOf('?'));
    for (qsizetype i = 1; i < lines.size(); ++i) {
        const auto colon = lines[i].indexOf(':');
        if (colon > 0) {
            request.headers.insert(lines[i].left(colon).trimmed().toLower(), lines[i].mid(colon + 1).trimmed());
        }
    }
    if (request.headers.contains("transfer-encoding")) {
        return {};
    }
    if (request.headers.contains("content-length")) {
        bool good = false;
        request.length = request.headers.value("content-length").toLongLong(&good);
        if (!good || request.length < 0) {
            return {};
        }
    }
    return request;
}

QByteArray Request::cookie(const QByteArray &name) const
{
    const auto all = headers.value("cookie").split(';');
    for (const auto &one : all) {
        const auto pair = one.trimmed();
        if (pair.startsWith(name + '=')) {
            return pair.mid(name.size() + 1);
        }
    }
    return {};
}

Door::Door(const QString &folder, QObject *parent)
    : QObject(parent)
    , m_server(new QTcpServer(this))
    , m_folder(folder)
{
    m_server->setMaxPendingConnections(visitors);
    connect(m_server, &QTcpServer::newConnection, this, &Door::welcome);
}

Door::~Door()
{
    close();
}

QString Door::cleaned(const QByteArray &encoded)
{
    auto name = QUrl::fromPercentEncoding(encoded).normalized(QString::NormalizationForm_C);
    // Windows sends backslashes, everything before the last one is a folder.
    name.replace(u'\\', u'/');
    name = name.section(u'/', -1);
    QString plain;
    for (const auto &c : std::as_const(name)) {
        if (c.isPrint() || c.isSurrogate()) {
            plain += c;
        }
    }
    plain = plain.simplified();
    while (plain.startsWith(u'.')) {
        plain.remove(0, 1);
    }
    // Room for the ending is more important than for the rest.
    if (plain.size() > 120) {
        const auto ending = u'.' + plain.section(u'.', -1).left(12);
        plain = plain.left(120 - ending.size()) + ending;
    }
    return plain;
}

bool Door::isNear(const QHostAddress &address)
{
    bool four = false;
    const quint32 number = address.toIPv4Address(&four);
    if (four) {
        const QHostAddress plain(number);
        for (const auto &net : {"10.0.0.0/8"_L1, "172.16.0.0/12"_L1, "192.168.0.0/16"_L1, "169.254.0.0/16"_L1, "127.0.0.0/8"_L1}) {
            if (plain.isInSubnet(QHostAddress::parseSubnet(net))) {
                return true;
            }
        }
        return false;
    }
    return address.isLoopback() || address.isInSubnet(QHostAddress::parseSubnet(u"fe80::/10"_s))
        || address.isInSubnet(QHostAddress::parseSubnet(u"fc00::/7"_s));
}

void Door::open(int port, const QByteArray &key, const QString &pin)
{
    close();
    m_key = key;
    m_pin = pin;
    m_wrong = 0;
    QDir().mkpath(m_folder);
    if (!m_server->listen(QHostAddress::Any, quint16(port)) && port != 0) {
        m_server->listen(QHostAddress::Any, 0);
    }
    Q_EMIT opened(m_server->isListening() ? m_server->serverPort() : 0);
}

void Door::close()
{
    m_server->close();
    const auto sockets = m_visits.keys();
    for (auto *socket : sockets) {
        drop(socket);
    }
    m_key.clear();
    m_pin.clear();
}

void Door::offer(const QStringList &paths)
{
    m_offers = paths;
}

void Door::welcome()
{
    while (auto *socket = m_server->nextPendingConnection()) {
        if (!isNear(socket->peerAddress()) || m_visits.size() >= visitors) {
            socket->abort();
            socket->deleteLater();
            continue;
        }
        m_visits.insert(socket, std::make_shared<Visit>());
        socket->setReadBufferSize(1 << 20);
        connect(socket, &QTcpSocket::readyRead, this, [this, socket] { listen(socket); });
        connect(socket, &QTcpSocket::disconnected, this, [this, socket] { drop(socket); });
        // Whoever says nothing does not keep a place for ever.
        auto *patience = new QTimer(socket);
        patience->setInterval(60'000);
        connect(patience, &QTimer::timeout, this, [this, socket] { drop(socket); });
        connect(socket, &QTcpSocket::readyRead, patience, qOverload<>(&QTimer::start));
        connect(socket, &QTcpSocket::bytesWritten, patience, qOverload<>(&QTimer::start));
        patience->start();
    }
}

void Door::drop(QTcpSocket *socket)
{
    const auto visit = m_visits.take(socket);
    if (!visit) {
        return;
    }
    if (visit->file && !visit->over) {
        const auto name = visit->name;
        visit->file->remove();
        Q_EMIT broken(name);
    }
    socket->disconnect(this);
    socket->abort();
    socket->deleteLater();
}

void Door::listen(QTcpSocket *socket)
{
    const auto visit = m_visits.value(socket);
    if (!visit || visit->over) {
        socket->readAll();
        return;
    }
    if (visit->request) {
        feed(socket, *visit, socket->readAll());
        return;
    }
    visit->head += socket->read(longestHead + 4 - visit->head.size());
    // Many browsers try an encrypted connection first and wait for an answer.
    // They only go on when they are refused.
    if (const char first = visit->head.isEmpty() ? 'G' : visit->head.front(); first < 'A' || first > 'Z') {
        drop(socket);
        return;
    }
    const auto end = visit->head.indexOf("\r\n\r\n");
    if (end < 0) {
        if (visit->head.size() > longestHead) {
            answer(socket, 400, "text/plain", "Too long");
        }
        return;
    }
    const auto rest = visit->head.mid(end + 4);
    visit->request = Request::parse(visit->head.left(end));
    if (!visit->request) {
        answer(socket, 400, "text/plain", "What?");
        return;
    }
    begin(socket, *visit);
    if (!visit->over && m_visits.contains(socket)) {
        feed(socket, *visit, rest + socket->readAll());
    }
}

bool Door::knows(const Request &request) const
{
    return !m_key.isEmpty() && same(request.cookie("pideck"), m_key);
}

/// Decides who may do what. Everything but the way in needs the cookie.
void Door::begin(QTcpSocket *socket, Visit &visit)
{
    const auto &request = *visit.request;
    const auto &path = request.path;
    const bool get = request.method == "GET";
    const auto cookie = "Set-Cookie: pideck=" + m_key + "; Path=/; HttpOnly; SameSite=Strict\r\n";
    if (get && path.startsWith("/k/")) {
        if (!m_key.isEmpty() && same(path.mid(3), m_key)) {
            Q_EMIT entered();
            // Not sent on to another address: some browsers would forget the
            // cookie on the way. The page tidies up the address itself.
            answer(socket, 200, "text/html; charset=utf-8", resource(u"phone.html"_s), cookie);
        } else {
            answer(socket, 403, "text/html; charset=utf-8", resource(u"pin.html"_s));
        }
        return;
    }
    if (request.method == "POST" && path == "/pin") {
        if (request.length < 0 || request.length > 64) {
            answer(socket, 400, "text/plain", "What?");
        }
        visit.left = request.length;
        return;
    }
    if (get && path == "/favicon.ico") {
        answer(socket, 404, "text/plain", {});
        return;
    }
    if (!knows(request)) {
        answer(socket, get ? 200 : 403, "text/html; charset=utf-8", resource(u"pin.html"_s));
        return;
    }
    // Only a known visitor keeps the door open.
    Q_EMIT used();
    if (get && path == "/") {
        answer(socket, 200, "text/html; charset=utf-8", resource(u"phone.html"_s));
    } else if (get && path == "/files") {
        QJsonArray list;
        for (qsizetype i = 0; i < m_offers.size(); ++i) {
            const QFileInfo info(m_offers[i]);
            if (info.isFile()) {
                list << QJsonObject{{u"id"_s, i}, {u"name"_s, info.fileName()}, {u"size"_s, info.size()}};
            }
        }
        answer(socket, 200, "application/json", QJsonDocument(list).toJson(QJsonDocument::Compact));
    } else if (get && path.startsWith("/files/")) {
        bool good = false;
        const int number = path.mid(7).toInt(&good);
        if (good && number >= 0 && number < m_offers.size()) {
            send(socket, m_offers[number]);
        } else {
            answer(socket, 404, "text/plain", {});
        }
    } else if (request.method == "PUT" && path.startsWith("/files/")) {
        visit.name = cleaned(path.mid(7));
        if (visit.name.isEmpty()) {
            answer(socket, 400, "text/plain", "name");
        } else if (request.length < 0) {
            answer(socket, 411, "text/plain", "length");
        } else if (QStorageInfo(m_folder).bytesAvailable() - request.length < spare) {
            answer(socket, 507, "text/plain", "space");
        } else {
            visit.left = request.length;
            visit.file = std::make_unique<QFile>(m_folder + u'/' + QUuid::createUuid().toString(QUuid::Id128) + u".part"_s);
            if (!visit.file->open(QIODevice::WriteOnly)) {
                visit.file.reset();
                answer(socket, 507, "text/plain", "space");
                return;
            }
            visit.told.start();
            Q_EMIT progressed(visit.name, 0, request.length);
        }
    } else if (request.method == "POST" && path == "/text") {
        if (request.length < 0 || request.length > longestText) {
            answer(socket, 413, "text/plain", "length");
        } else {
            visit.left = request.length;
        }
    } else {
        answer(socket, get ? 404 : 405, "text/plain", {});
    }
}

void Door::feed(QTcpSocket *socket, Visit &visit, const QByteArray &data)
{
    const auto part = data.left(visit.left);
    visit.left -= part.size();
    if (visit.file) {
        if (visit.file->write(part) != part.size()) {
            visit.file->remove();
            visit.file.reset();
            Q_EMIT broken(visit.name);
            answer(socket, 507, "text/plain", "space");
            return;
        }
        if (visit.told.elapsed() > 200) {
            visit.told.start();
            Q_EMIT used();
            Q_EMIT progressed(visit.name, visit.request->length - visit.left, visit.request->length);
        }
    } else {
        visit.body += part;
    }
    if (visit.left == 0) {
        finish(socket, visit);
    }
}

void Door::finish(QTcpSocket *socket, Visit &visit)
{
    if (visit.file) {
        const bool good = visit.file->flush();
        const auto path = visit.file->fileName();
        visit.file->close();
        visit.file.reset();
        if (good) {
            answer(socket, 200, "text/plain", "ok");
            Q_EMIT arrived(visit.name, path);
        } else {
            QFile::remove(path);
            answer(socket, 507, "text/plain", "space");
            Q_EMIT broken(visit.name);
        }
    } else if (visit.request->path == "/pin") {
        // `pin=123456`, as a form sends it.
        const auto pin = visit.body.startsWith("pin=") ? visit.body.mid(4) : visit.body;
        if (m_wrong < attempts && !m_pin.isEmpty() && same(pin, m_pin.toUtf8())) {
            m_wrong = 0;
            Q_EMIT entered();
            answer(socket, 303, "text/plain", {},
                   "Set-Cookie: pideck=" + m_key + "; Path=/; HttpOnly; SameSite=Strict\r\nLocation: /\r\n");
            return;
        }
        if (++m_wrong == attempts) {
            Q_EMIT locked();
        }
        answer(socket, 403, "text/html; charset=utf-8", resource(u"pin.html"_s));
    } else if (visit.request->path == "/text") {
        answer(socket, 200, "text/plain", "ok");
        Q_EMIT said(QString::fromUtf8(visit.body));
    } else {
        answer(socket, 400, "text/plain", {});
    }
}

void Door::answer(QTcpSocket *socket, int status, const QByteArray &type, const QByteArray &body, const QByteArray &more)
{
    const auto visit = m_visits.value(socket);
    if (!visit || visit->over) {
        return;
    }
    visit->over = true;
    socket->write("HTTP/1.1 " + QByteArray::number(status) + ' ' + reason(status) + "\r\nContent-Type: " + type
                  + "\r\nContent-Length: " + QByteArray::number(body.size())
                  + "\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n"
                    "Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; "
                    "img-src data:; form-action 'self'; frame-ancestors 'none'\r\n"
                  + more + "\r\n" + body);
    socket->disconnectFromHost();
}

void Door::send(QTcpSocket *socket, const QString &path)
{
    auto *file = new QFile(path, socket);
    if (!file->open(QIODevice::ReadOnly)) {
        answer(socket, 404, "text/plain", {});
        return;
    }
    const auto visit = m_visits.value(socket);
    visit->over = true;
    socket->write("HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: " + QByteArray::number(file->size())
                  + "\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n"
                    "Content-Disposition: attachment; filename*=UTF-8''"
                  + QUrl::toPercentEncoding(QFileInfo(path).fileName()) + "\r\n\r\n");
    // Piece by piece, a film does not fit into memory.
    const auto pump = [socket, file, this] {
        while (socket->bytesToWrite() < 1 << 20 && !file->atEnd()) {
            const auto piece = file->read(256 * 1024);
            if (piece.isEmpty()) {
                drop(socket);
                return;
            }
            socket->write(piece);
        }
        if (file->atEnd()) {
            socket->disconnectFromHost();
        }
    };
    connect(socket, &QTcpSocket::bytesWritten, file, pump);
    pump();
}
