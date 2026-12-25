// A Flathub for tests, with programs nobody has.
#pragma once

#include <QTcpServer>
#include <QTcpSocket>
#include <QVariantList>

using namespace Qt::StringLiterals;

/// Answers like the real one.
class Flathub : public QTcpServer
{
public:
    Flathub()
    {
        listen(QHostAddress::LocalHost);
        connect(this, &QTcpServer::newConnection, this, [this] {
            auto *socket = nextPendingConnection();
            connect(socket, &QTcpSocket::readyRead, this, [this, socket] {
                m_heard[socket] += socket->readAll();
                const auto &heard = m_heard[socket];
                const auto head = heard.indexOf("\r\n\r\n");
                if (head < 0) {
                    return;
                }
                qsizetype length = 0;
                const auto lines = heard.left(head).split('\n');
                for (const auto &line : lines) {
                    if (line.toLower().startsWith("content-length:")) {
                        length = line.mid(15).trimmed().toLongLong();
                    }
                }
                if (heard.size() < head + 4 + length) {
                    return;
                }
                const auto path = heard.split(' ').value(1);
                asked << path;
                body = heard.mid(head + 4, length);
                const auto answer = answers.value(path.split('?').first());
                m_heard.remove(socket);
                socket->write((answer.isEmpty() ? QByteArray("HTTP/1.1 404 Not Found") : QByteArray("HTTP/1.1 200 OK")) + "\r\nConnection: close\r\nContent-Length: " + QByteArray::number(answer.size()) + "\r\n\r\n" + answer);
                socket->disconnectFromHost();
            });
        });
    }
    QString address() const { return u"http://127.0.0.1:%1"_s.arg(serverPort()); }

    QHash<QByteArray, QByteArray> answers;
    QList<QByteArray> asked;
    QByteArray body;

private:
    QHash<QTcpSocket *, QByteArray> m_heard;
};

inline QByteArray hit(const QByteArray &id, const QByteArray &name, const QByteArray &arches = R"(["x86_64","aarch64"])", int installs = 100)
{
    return R"({"app_id":")" + id + R"(","id":"x","name":")" + name + R"(","summary":"What it does","type":"desktop-application","icon":"https://dl.example.org/)" + id
        + R"(.png","developer_name":"Somebody","verification_verified":true,"installs_last_month":)" + QByteArray::number(installs) + R"(,"arches":)" + arches + "}";
}

inline QByteArray hits(const QList<QByteArray> &all)
{
    return R"({"query":"","page":1,"totalHits":3,"hits":[)" + all.join(',') + "]}";
}

inline QStringList names(const QVariantList &programs)
{
    QStringList names;
    for (const auto &one : programs) {
        names << one.toMap().value(u"name"_s).toString();
    }
    return names;
}

inline QStringList picks(const QVariant &program)
{
    QStringList picks;
    const auto sources = program.toMap().value(u"sources"_s).toList();
    for (const auto &one : sources) {
        picks << one.toMap().value(u"pick"_s).toString();
    }
    return picks;
}

inline const QByteArray sheet = R"json({"type":"desktop-application","id":"org.example.Skizze","name":"Skizze","summary":"Zeichnen",
    "description":"<p>Mit <a href='https://bad.example'>Links</a> und <img src='https://bad.example/x.png'/>Bildern &amp; mehr.</p><script>x</script><ul><li>Ebenen</li></ul>",
    "developer_name":"Studio","icon":"https://dl.example.org/skizze.png","urls":{"homepage":"http://example.org"},
    "project_license":"GPL-3.0-only","is_free_license":true,"is_eol":false,
    "metadata":{"flathub::verification::verified":true},
    "releases":[{"version":"5.1"},{"version":"5.0"}],
    "screenshots":[{"caption":"Leinwand","default":true,"sizes":[
        {"width":"224","height":"126","scale":"1x","src":"https://dl.example.org/224.png"},
        {"width":"752","height":"423","scale":"1x","src":"https://dl.example.org/752.png"},
        {"width":"1248","height":"702","scale":"1x","src":"https://dl.example.org/1248.png"},
        {"width":"3840","height":"2160","scale":"1x","src":"https://dl.example.org/orig.png"}]},
        {"sizes":[{"width":"300","height":"200","scale":"1x","src":"http://dl.example.org/plain.png"}]}]})json";
