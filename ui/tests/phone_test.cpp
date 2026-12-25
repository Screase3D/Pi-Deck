// The exchange with a phone: the code for the camera, the web server with its
// locks, and where files end up.
#include "door.h"
#include "exchange.h"
#include "qrcode.h"

#include <QCryptographicHash>
#include <QDir>
#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QSignalSpy>
#include <QStandardPaths>
#include <QTcpSocket>
#include <QTemporaryDir>
#include <QTest>
#include <QUrl>

using namespace Qt::StringLiterals;

namespace {

struct Answer
{
    int status = 0;
    QByteArray head;
    QByteArray body;
};

QByteArray fileText(const QString &path)
{
    QFile file(path);
    return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
}

} // namespace

class PhoneTest : public QObject
{
    Q_OBJECT

    QTemporaryDir m_home;
    int m_port = 0;

    /// As a browser would, but in one piece.
    Answer ask(const QByteArray &first, const QByteArray &body = {}, const QByteArray &headers = {}) const
    {
        QTcpSocket socket;
        socket.connectToHost(QHostAddress::LocalHost, quint16(m_port));
        QByteArray all = first + " HTTP/1.1\r\nHost: deck\r\n" + headers;
        if (!first.startsWith("GET")) {
            all += "Content-Length: " + QByteArray::number(body.size()) + "\r\n";
        }
        socket.write(all + "\r\n" + body);
        QByteArray got;
        QElapsedTimer time;
        time.start();
        while (time.elapsed() < 5000 && socket.state() != QAbstractSocket::UnconnectedState) {
            // The server lives in this thread.
            QTest::qWait(5);
            got += socket.readAll();
        }
        got += socket.readAll();
        const auto end = got.indexOf("\r\n\r\n");
        return {got.mid(9, 3).toInt(), got.left(end), got.mid(end + 4)};
    }

private Q_SLOTS:
    void initTestCase()
    {
        qputenv("HOME", m_home.path().toUtf8());
        QDir().mkpath(m_home.path() + u"/.config"_s);
        qputenv("XDG_CONFIG_HOME", (m_home.path() + u"/.config"_s).toUtf8());
    }

    void codesHaveTheRightShape()
    {
        const QByteArray text("http://192.168.178.123:8475/k/0123456789abcdef0123456789abcdef");
        const auto rows = qrcode::encode(text);
        QCOMPARE(rows.size(), 33);
        QCOMPARE(rows.first().first(8), "11111110");
        QCOMPARE(rows.last().first(8), "11111110");
        if (const auto out = qEnvironmentVariable("QR_OUT"); !out.isEmpty()) {
            // For a look with a real reader.
            qrcode::Provider provider;
            for (const int length : {5, 20, 40, 62, 80, 110, 150, 200}) {
                const auto some = text.repeated(4).left(length);
                const auto image = provider.requestImage(QString::fromLatin1(QUrl::toPercentEncoding(QString::fromLatin1(some))), nullptr, {});
                image.scaled(image.size() * 8).save(out + u"/%1.png"_s.arg(length));
            }
        }
        QVERIFY(qrcode::encode(QByteArray(300, 'x')).isEmpty());
        // Checked once with a reader, it must not change by accident.
        QCOMPARE(QCryptographicHash::hash(rows.join('\n'), QCryptographicHash::Sha256).toHex().first(16), "f67b74cf9762ea13");
    }

    void namesNeverBecomePaths()
    {
        QCOMPARE(Door::cleaned("holiday%20photo.jpg"), u"holiday photo.jpg"_s);
        QCOMPARE(Door::cleaned("..%2F..%2Fetc%2Fpasswd"), u"passwd"_s);
        QCOMPARE(Door::cleaned("C:%5CUsers%5Cme%5Cgame.iso"), u"game.iso"_s);
        QCOMPARE(Door::cleaned(".bashrc"), u"bashrc"_s);
        QCOMPARE(Door::cleaned("a%00b%0Ac.txt"), u"abc.txt"_s);
        QVERIFY(Door::cleaned("..").isEmpty() && Door::cleaned("%2F").isEmpty());
        const auto lengthy = Door::cleaned(QByteArray(500, 'x') + ".pdf");
        QVERIFY(lengthy.size() <= 120 && lengthy.endsWith(".pdf"_L1));
    }

    void strangersStayOutside()
    {
        QVERIFY(Door::isNear(QHostAddress(u"192.168.178.20"_s)));
        QVERIFY(Door::isNear(QHostAddress(u"::ffff:10.1.2.3"_s)));
        QVERIFY(Door::isNear(QHostAddress(u"fe80::1"_s)));
        QVERIFY(Door::isNear(QHostAddress(u"fd00::1"_s)));
        QVERIFY(!Door::isNear(QHostAddress(u"8.8.8.8"_s)));
        QVERIFY(!Door::isNear(QHostAddress(u"172.32.0.1"_s)));
        QVERIFY(!Door::isNear(QHostAddress(u"2001:db8::1"_s)));
        QVERIFY(!Request::parse("GET / HTTP/1.1\r\nTransfer-Encoding: chunked"));
        QVERIFY(!Request::parse("GET / HTTP/1.1\r\nContent-Length: -5"));
        QVERIFY(!Request::parse("nonsense"));
    }

    void browsersThatWantToEncryptAreRefusedAtOnce()
    {
        Door door(m_home.path() + u"/arriving"_s);
        QSignalSpy opened(&door, &Door::opened);
        door.open(0, "secret", u"123456"_s);
        QTcpSocket socket;
        socket.connectToHost(QHostAddress::LocalHost, opened.value(0).value(0).toUInt());
        QVERIFY(socket.waitForConnected(1000));
        QSignalSpy closed(&socket, &QTcpSocket::disconnected);
        // How a greeting of TLS begins.
        socket.write(QByteArray::fromHex("1603010200010001fc0303"));
        QTRY_COMPARE_WITH_TIMEOUT(closed.size(), 1, 1000);
        door.close();
        // Without a tunnel, answers leave through the address they came to.
        QVERIFY(Exchange::tunnelTo(QHostAddress(u"127.0.0.1"_s), 8).isEmpty());
        QVERIFY(Exchange::tunnelTo(QHostAddress(), 24).isEmpty());
    }

    void onlyWhoHasTheKeyComesIn()
    {
        const QByteArray cookie("Cookie: other=1; pideck=secret\r\n");
        Door door(m_home.path() + u"/arriving"_s);
        QSignalSpy opened(&door, &Door::opened);
        QSignalSpy entered(&door, &Door::entered);
        QSignalSpy arrived(&door, &Door::arrived);
        QSignalSpy said(&door, &Door::said);
        QSignalSpy locked(&door, &Door::locked);
        door.open(0, "secret", u"123456"_s);
        m_port = opened.value(0).value(0).toInt();
        QVERIFY(m_port > 0);

        // Without the cookie there is only the question for the number.
        QVERIFY(ask("GET /").body.contains("name=\"pin\""));
        QVERIFY(ask("GET /files").body.contains("name=\"pin\""));
        QCOMPARE(ask("PUT /files/x.txt", "data").status, 403);
        QCOMPARE(ask("POST /text", "words").status, 403);
        QCOMPARE(ask("GET /", {}, "Cookie: pideck=secre\r\n").status, 200);
        QCOMPARE(ask("GET /k/wrong").status, 403);
        QCOMPARE(arrived.size() + said.size() + entered.size(), 0);

        // The code of the camera.
        const auto way = ask("GET /k/secret");
        QCOMPARE(way.status, 200);
        QVERIFY(way.head.contains("Set-Cookie: pideck=secret; Path=/; HttpOnly; SameSite=Strict"));
        QVERIFY(way.body.contains("id=\"drop\""));
        QCOMPARE(entered.size(), 1);

        const QByteArray data = QByteArray("0123456789").repeated(300'000);
        QCOMPARE(ask("PUT /files/My%20Game.gba", data, cookie).status, 200);
        QCOMPARE(arrived.size(), 1);
        QCOMPARE(arrived.first().at(0).toString(), u"My Game.gba"_s);
        QCOMPARE(fileText(arrived.first().at(1).toString()), data);
        QCOMPARE(ask("PUT /files/empty.txt", {}, cookie).status, 200);
        QCOMPARE(arrived.size(), 2);

        QCOMPARE(ask("POST /text", "https://example.org/ä", cookie).status, 200);
        QCOMPARE(said.first().first().toString(), u"https://example.org/ä"_s);
        QCOMPARE(ask("POST /text", QByteArray(200'000, 'x'), cookie).status, 413);
        QCOMPARE(ask("DELETE /files/0", {}, cookie).status, 405);

        // Only what was offered can be fetched.
        const auto offered = m_home.path() + u"/plan ä.pdf"_s;
        QFile file(offered);
        QVERIFY(file.open(QIODevice::WriteOnly));
        file.write(data);
        file.close();
        door.offer({offered});
        const auto list = QJsonDocument::fromJson(ask("GET /files", {}, cookie).body).array();
        QCOMPARE(list.size(), 1);
        QCOMPARE(list[0]["name"_L1].toString(), u"plan ä.pdf"_s);
        const auto fetched = ask("GET /files/0", {}, cookie);
        QCOMPARE(fetched.body, data);
        QVERIFY(fetched.head.contains("filename*=UTF-8''plan%20%C3%A4.pdf"));
        QCOMPARE(ask("GET /files/1", {}, cookie).status, 404);
        QCOMPARE(ask("GET /files/..%2F..%2Fetc%2Fpasswd", {}, cookie).status, 404);

        // The number is only good for a few attempts.
        QCOMPARE(ask("POST /pin", "pin=123456").status, 303);
        for (int i = 0; i < 5; ++i) {
            QCOMPARE(ask("POST /pin", "pin=000000").status, 403);
        }
        QCOMPARE(locked.size(), 1);
        QCOMPARE(ask("POST /pin", "pin=123456").status, 403);

        // Whoever leaves in the middle leaves nothing behind.
        QSignalSpy broken(&door, &Door::broken);
        QTcpSocket socket;
        socket.connectToHost(QHostAddress::LocalHost, quint16(m_port));
        socket.write("PUT /files/half.txt HTTP/1.1\r\nContent-Length: 100\r\n" + cookie + "\r\nabc");
        QTest::qWait(100);
        socket.abort();
        QTRY_COMPARE(broken.size(), 1);
        QVERIFY(QDir(m_home.path() + u"/arriving"_s).entryList({u"*.part"_s}, QDir::Files).size() == 2);

        door.close();
        QCOMPARE(ask("GET /").status, 0);
    }

    void everythingFindsItsPlace()
    {
        const auto games = m_home.path() + u"/Roms"_s;
        QDir().mkpath(games + u"/GBA"_s);
        const auto place = [&games](const QString &name, bool plain = false) { return Exchange::placeOf(name, u"/nowhere"_s, games, plain); };
        QCOMPARE(place(u"x.gba"_s).folder, games + u"/GBA"_s);
        QCOMPARE(place(u"x.gba"_s).kind, u"games"_s);
        QCOMPARE(place(u"x.gba"_s, true).kind, u"downloads"_s);
        QCOMPARE(place(u"Photo.HEIC"_s).kind, u"pictures"_s);
        QCOMPARE(place(u"song.mp3"_s).kind, u"music"_s);
        QCOMPARE(place(u"film.mp4"_s).kind, u"videos"_s);
        QCOMPARE(place(u"manual.pdf"_s).kind, u"documents"_s);
        // Could be anything, and is no PSP game.
        QCOMPARE(place(u"debian.iso"_s).kind, u"downloads"_s);
        QCOMPARE(place(u"tool.deb"_s).kind, u"downloads"_s);

        const QTemporaryDir dir;
        QCOMPARE(Exchange::freeName(dir.path(), u"a.tar.gz"_s), u"a.tar.gz"_s);
        QFile file(dir.path() + u"/a.txt"_s);
        QVERIFY(file.open(QIODevice::WriteOnly));
        QCOMPARE(Exchange::freeName(dir.path(), u"a.txt"_s), u"a (2).txt"_s);
    }

    void theWholeWay()
    {
        auto *exchange = Exchange::create(nullptr, nullptr);
        exchange->setGames(m_home.path() + u"/Roms"_s);
        if (Exchange::ownAddress().isEmpty()) {
            QSignalSpy failed(exchange, &Exchange::failed);
            exchange->start();
            QCOMPARE(failed.size(), 1);
            QSKIP("no network here");
        }
        QSignalSpy arrived(exchange, &Exchange::arrived);
        exchange->start();
        QTRY_VERIFY(exchange->running());
        QCOMPARE(exchange->pin().size(), 6);
        const QUrl link(exchange->link());
        m_port = link.port();
        const auto key = link.path().mid(3).toLatin1();
        QCOMPARE(key.size(), 32);
        QCOMPARE(ask("PUT /files/run.gba", "game", "Cookie: pideck=" + key + "\r\n").status, 200);
        QTRY_COMPARE(arrived.size(), 1);
        QCOMPARE(fileText(m_home.path() + u"/Roms/GBA/run.gba"_s), "game");
        QCOMPARE(exchange->received().size(), 1);
        exchange->stop();
        QVERIFY(!exchange->running() && exchange->link().isEmpty());
        QTest::qWait(50);
        QCOMPARE(ask("GET /").status, 0);
    }
};

QTEST_GUILESS_MAIN(PhoneTest)
#include "phone_test.moc"
