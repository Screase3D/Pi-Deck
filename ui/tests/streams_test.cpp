// Reads settings as Moonlight writes them, wakes a computer that is not one
// and starts a stand-in for Moonlight.
#include "games.h"
#include "streams.h"

#include <QDir>
#include <QFile>
#include <QSettings>
#include <QSignalSpy>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTemporaryDir>
#include <QTest>
#include <QUdpSocket>

using namespace Qt::StringLiterals;

namespace {

const auto mac = QByteArray::fromHex("0200000a0b0c");

void put(const QString &path, const QByteArray &data)
{
    QDir().mkpath(QFileInfo(path).path());
    QFile file(path);
    QVERIFY(file.open(QIODevice::WriteOnly));
    file.write(data);
}

} // namespace

class StreamsTest : public QObject
{
    Q_OBJECT

    QTemporaryDir m_home;
    QString m_settings;
    QTcpServer m_computer;
    QByteArray m_answer;

    void write(const QString &file, int port)
    {
        QSettings settings(file, QSettings::IniFormat);
        settings.beginWriteArray(u"hosts"_s);
        settings.setArrayIndex(0);
        settings.setValue(u"hostname"_s, u"WORKSHOP"_s);
        settings.setValue(u"uuid"_s, u"AAAA-1"_s);
        settings.setValue(u"mac"_s, mac);
        settings.setValue(u"localaddress"_s, u"127.0.0.1"_s);
        settings.setValue(u"localport"_s, port);
        settings.setValue(u"manualaddress"_s, u""_s);
        settings.setValue(u"srvcert"_s, QByteArray("-----BEGIN CERTIFICATE-----"));
        settings.beginWriteArray(u"apps"_s);
        auto app = [&settings, i = 0](int id, const QString &name, bool hidden) mutable {
            settings.setArrayIndex(i++);
            settings.setValue(u"id"_s, id);
            settings.setValue(u"name"_s, name);
            settings.setValue(u"hidden"_s, hidden);
        };
        app(7, u"Desktop"_s, false);
        app(8, u"Secret"_s, true);
        app(9, u"Night Express"_s, false);
        settings.endArray();
        // Seen in the network, but never paired.
        settings.setArrayIndex(1);
        settings.setValue(u"hostname"_s, u"NEIGHBOUR"_s);
        settings.setValue(u"uuid"_s, u"BBBB-2"_s);
        settings.endArray();
    }

private Q_SLOTS:
    void initTestCase()
    {
        const auto home = m_home.path();
        qputenv("HOME", home.toUtf8());
        qputenv("XDG_CONFIG_HOME", (home + u"/config"_s).toUtf8());
        qputenv("XDG_CACHE_HOME", (home + u"/cache"_s).toUtf8());
        qputenv("XDG_DATA_HOME", (home + u"/data"_s).toUtf8());
        put(home + u"/bin/moonlight-qt"_s, "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$HOME/called\"\n");
        QFile::setPermissions(home + u"/bin/moonlight-qt"_s, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        qputenv("PATH", (home + u"/bin:"_s + qEnvironmentVariable("PATH")).toUtf8());
        m_settings = home + u"/config/Moonlight Game Streaming Project/Moonlight.conf"_s;

        QVERIFY(m_computer.listen(QHostAddress::LocalHost));
        connect(&m_computer, &QTcpServer::newConnection, this, [this] {
            auto *socket = m_computer.nextPendingConnection();
            connect(socket, &QTcpSocket::readyRead, socket, [this, socket] {
                socket->readAll();
                if (m_answer.isEmpty()) {
                    socket->abort();
                    return;
                }
                socket->write("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: " + QByteArray::number(m_answer.size()) + "\r\n\r\n"
                              + m_answer);
                socket->disconnectFromHost();
            });
        });
        write(m_settings, m_computer.serverPort());
        put(home + u"/cache/Moonlight Game Streaming Project/Moonlight/boxart/AAAA-1/9.png"_s, "x");
        put(home + u"/cache/Moonlight Game Streaming Project/Moonlight/boxart/AAAA-1/7.png"_s, "");
    }

    void readsWhatMoonlightKnows()
    {
        const auto hosts = Streams::read(m_settings, u"/covers"_s);
        QCOMPARE(hosts.size(), 1);
        const auto host = hosts.first().toMap();
        QCOMPARE(host.value(u"name"_s).toString(), u"WORKSHOP"_s);
        QVERIFY(host.value(u"wakes"_s).toBool());
        QCOMPARE(host.value(u"addresses"_s).toList().size(), 1);
        QCOMPARE(host.value(u"apps"_s).toList().size(), 2);
        QVERIFY(Streams::read(u"/does/not/exist"_s, {}).isEmpty());
    }

    void callsMoonlightAsWished()
    {
        QCOMPARE(Streams::arguments(u"A"_s, u"My Game"_s, {{u"size"_s, u"1080"_s}, {u"fps"_s, 60}, {u"rate"_s, 20}, {u"codec"_s, u"HEVC"_s}}),
                 QStringList({u"stream"_s, u"A"_s, u"My Game"_s, u"--1080"_s, u"--fps"_s, u"60"_s, u"--bitrate"_s, u"20000"_s,
                              u"--video-codec"_s, u"HEVC"_s, u"--display-mode"_s, u"fullscreen"_s}));
        QVERIFY(Streams::arguments(u"A"_s, u"B"_s, {{u"size"_s, u"1024x600"_s}}).join(u' ').contains("--resolution 1024x600"_L1));
        // Nothing that only looks like a size.
        QCOMPARE(Streams::arguments(u"A"_s, u"B"_s, {{u"size"_s, u"--quit"_s}, {u"codec"_s, u"auto"_s}}).size(), 5);
    }

    void understandsTheAnswers()
    {
        QCOMPARE(Streams::parse("<root status_code=\"200\"><state>SUNSHINE_SERVER_BUSY</state><currentgame>9</currentgame></root>")
                     .value(u"running"_s).toInt(), 9);
        QCOMPARE(Streams::parse("<root><state>SUNSHINE_SERVER_FREE</state><currentgame>9</currentgame></root>").value(u"running"_s).toInt(), 0);
        QVERIFY(Streams::parse("<html>Router</html>").isEmpty());
        QCOMPARE(Streams::magicPacket(mac).size(), 102);
        QVERIFY(Streams::magicPacket(QByteArray(6, '\0')).isEmpty());
        QVERIFY(Streams::magicPacket("short").isEmpty());
    }

    void wakesAndStarts()
    {
        QUdpSocket ear;
        QVERIFY(ear.bind(QHostAddress::LocalHost, 47009));
        auto *streams = Streams::create(nullptr, nullptr);
        QTRY_COMPARE(streams->hosts().size(), 1);
        QVERIFY(streams->installed());
        const auto host = [streams] { return streams->hosts().first().toMap(); };
        QVERIFY(!host().contains(u"mac"_s));
        QVERIFY(host().value(u"apps"_s).toList().at(0).toMap().value(u"cover"_s).toString().isEmpty());
        QVERIFY(host().value(u"apps"_s).toList().at(1).toMap().value(u"cover"_s).toString().endsWith("/9.png"_L1));

        // Nobody answers.
        streams->setWatched(true);
        QTRY_COMPARE(host().value(u"state"_s).toString(), u"off"_s);
        streams->setWishes({{u"size"_s, u"720"_s}, {u"fps"_s, 60}});
        QSignalSpy started(Games::create(nullptr, nullptr), &Games::started);
        streams->start(u"AAAA-1"_s, u"Night Express"_s);
        QCOMPARE(streams->waking().value(u"host"_s).toString(), u"AAAA-1"_s);
        QTRY_VERIFY(ear.hasPendingDatagrams());
        QByteArray packet(200, '\0');
        packet.resize(ear.readDatagram(packet.data(), packet.size()));
        QCOMPARE(packet, Streams::magicPacket(mac));
        QCOMPARE(started.size(), 0);

        // Awake now.
        m_answer = "<root><state>SUNSHINE_SERVER_BUSY</state><currentgame>7</currentgame></root>";
        QTRY_COMPARE_WITH_TIMEOUT(started.size(), 1, 8000);
        QVERIFY(streams->waking().isEmpty());
        QCOMPARE(host().value(u"running"_s).toString(), u"Desktop"_s);
        QCOMPARE(started.first().at(0).toMap().value(u"title"_s).toString(), u"Night Express"_s);
        QFile called(m_home.path() + u"/called"_s);
        QTRY_VERIFY(called.exists() && called.size() > 0);
        QVERIFY(called.open(QIODevice::ReadOnly));
        QVERIFY(called.readAll().startsWith("stream\nAAAA-1\nNight Express\n--720\n--fps\n60\n"));

        // Moonlight has forgotten the computer.
        QFile::remove(m_settings);
        put(m_settings, "[General]\n");
        QTRY_VERIFY(streams->hosts().isEmpty());
    }
};

QTEST_GUILESS_MAIN(StreamsTest)
#include "streams_test.moc"
