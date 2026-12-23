#include "consoles.h"
#include "discs.h"
#include "games.h"

#include <QDir>
#include <QFile>
#include <QTemporaryDir>
#include <QTest>
#include <QtEndian>
#include <zlib.h>

using namespace Qt::StringLiterals;

namespace {

template<typename T>
QByteArray le(T value)
{
    QByteArray data(sizeof(T), '\0');
    qToLittleEndian(value, data.data());
    return data;
}

QByteArray sfo(const QByteArray &title)
{
    const QByteArray keys("DISC_ID\0TITLE\0\0\0", 16);
    const QByteArray id("ULES00001\0\0\0", 12);
    QByteArray data("\0PSF", 4);
    data += le<quint32>(0x101) + le<quint32>(52) + le<quint32>(68) + le<quint32>(2);
    data += le<quint16>(0) + le<quint16>(0x204) + le<quint32>(10) + le<quint32>(12) + le<quint32>(0);
    data += le<quint16>(8) + le<quint16>(0x204) + le<quint32>(quint32(title.size()) + 1) + le<quint32>(64) + le<quint32>(12);
    return data + keys + id + title + '\0';
}

QByteArray entry(const QByteArray &name, quint32 sector, qsizetype size, bool folder)
{
    QByteArray data;
    const auto length = (33 + name.size() + 1) / 2 * 2;
    data += char(length);
    data += '\0';
    data += le(sector) + QByteArray(4, '\0') + le(quint32(size)) + QByteArray(4, '\0') + QByteArray(7, '\0');
    data += folder ? '\2' : '\0';
    data += QByteArray(6, '\0') + char(name.size()) + name;
    return data.leftJustified(length, '\0');
}

/// The smallest disc with a title and a picture.
QByteArray iso(const QByteArray &title, const QByteArray &picture)
{
    QByteArray data(24 * 2048, '\0');
    const auto put = [&data](int sector, const QByteArray &what) { data.replace(sector * 2048, what.size(), what); };
    put(16, "\1CD001\1");
    data.replace(16 * 2048 + 156, 34, entry(QByteArray(1, '\0'), 18, 2048, true));
    put(18, entry(QByteArray(1, '\0'), 18, 2048, true) + entry("UMD_DATA.BIN;1", 23, 10, false) + entry("PSP_GAME", 19, 2048, true));
    const auto label = sfo(title);
    put(19, entry("ICON0.PNG", 21, picture.size(), false) + entry("PARAM.SFO;1", 20, label.size(), false));
    put(20, label);
    put(21, picture);
    return data;
}

QByteArray cso(const QByteArray &disc)
{
    const auto blocks = disc.size() / 2048;
    QByteArray index;
    QByteArray body;
    const auto begin = quint32(24 + (blocks + 1) * 4);
    for (qsizetype i = 0; i < blocks; ++i) {
        const auto block = disc.mid(i * 2048, 2048);
        QByteArray packed(4096, '\0');
        z_stream stream = {};
        deflateInit2(&stream, 9, Z_DEFLATED, -15, 8, Z_DEFAULT_STRATEGY);
        stream.next_in = reinterpret_cast<Bytef *>(const_cast<char *>(block.constData()));
        stream.avail_in = 2048;
        stream.next_out = reinterpret_cast<Bytef *>(packed.data());
        stream.avail_out = 4096;
        deflate(&stream, Z_FINISH);
        packed.truncate(4096 - qsizetype(stream.avail_out));
        deflateEnd(&stream);
        // One of them stays as it is.
        const bool plain = i == 20;
        index += le(quint32(begin + quint32(body.size())) | (plain ? 0x8000'0000u : 0u));
        body += plain ? block : packed;
    }
    index += le(quint32(begin + quint32(body.size())));
    return "CISO" + le<quint32>(24) + le(quint64(disc.size())) + le<quint32>(2048) + QByteArray("\1\0\0\0", 4) + index + body;
}

} // namespace

class GamesTest : public QObject
{
    Q_OBJECT

    QTemporaryDir m_dir;
    QString write(const QString &name, const QByteArray &data)
    {
        const auto path = m_dir.filePath(name);
        QDir().mkpath(QFileInfo(path).path());
        QFile file(path);
        if (file.open(QIODevice::WriteOnly)) {
            file.write(data);
        }
        return path;
    }

private Q_SLOTS:
    void readsWhatAGameBringsAlong()
    {
        const QByteArray picture("\x89PNG picture");
        const auto disc = iso("Sturmfischer\xE2\x84\xA2", picture);
        for (const auto &path : {write(u"a.iso"_s, disc), write(u"b.cso"_s, cso(disc))}) {
            const auto label = discs::read(path);
            QVERIFY2(label, qPrintable(path));
            QCOMPARE(label->title, u"Sturmfischer™"_s);
            QCOMPARE(label->picture, picture);
            QVERIFY(label->scene.isEmpty());
        }
        const auto text = sfo("Klein");
        QByteArray pbp("\0PBP", 4);
        pbp += le<quint32>(0x10000) + le<quint32>(40) + le(quint32(40 + text.size()));
        pbp += le(quint32(40 + text.size() + picture.size()));
        const auto label = discs::read(write(u"EBOOT.PBP"_s, pbp.leftJustified(40, '\0') + text + picture));
        QVERIFY(label);
        QCOMPARE(label->title, u"Klein"_s);
        QCOMPARE(label->picture, picture);
    }

    void survivesBrokenFiles()
    {
        QVERIFY(!discs::read(write(u"empty.iso"_s, {})));
        QVERIFY(!discs::read(write(u"text.iso"_s, "hello")));
        auto broken = cso(iso("x", "y"));
        for (qsizetype i = 8; i < broken.size(); i += 37) {
            broken[i] = char(broken[i] ^ 0x5a);
        }
        discs::read(write(u"broken.cso"_s, broken));
        auto disc = iso("x", "y");
        for (qsizetype i = 16 * 2048 + 7; i < 21 * 2048; i += 11) {
            disc[i] = char(0xff);
        }
        discs::read(write(u"broken.iso"_s, disc));
        QVERIFY(discs::title(sfo("x").first(30)).isEmpty());
    }

    void knowsWhereAFileBelongs()
    {
        QCOMPARE(consoles::consoleOf(u"a.gba"_s, {}), u"gba"_s);
        QCOMPARE(consoles::consoleOf(u"a.GBC"_s, {u"Roms"_s}), u"gb"_s);
        QCOMPARE(consoles::consoleOf(u"a.iso"_s, {u"Roms"_s, u"PSP"_s}), u"psp"_s);
        QCOMPARE(consoles::consoleOf(u"a.iso"_s, {u"Roms"_s, u"GameCube"_s, u"Racing"_s}), u"gc"_s);
        QCOMPARE(consoles::consoleOf(u"a.cso"_s, {}), u"psp"_s);
        // Could be anything.
        QCOMPARE(consoles::consoleOf(u"a.iso"_s, {u"Downloads"_s}), QString());
        QCOMPARE(consoles::consoleOf(u"a.zip"_s, {}), QString());
        QCOMPARE(consoles::consoleOf(u"a.txt"_s, {u"PSP"_s}), QString());
        QCOMPARE(consoles::consoleOf(u"a.md"_s, {u"Mega Drive"_s}), u"md"_s);
        QCOMPARE(consoles::consoleOf(u"README.md"_s, {u"Projects"_s}), QString());
    }

    void findsSomethingToPlayWith()
    {
        const auto core = write(u"cores/mgba_libretro.so"_s, "x");
        consoles::Place place;
        place.command = [](const QString &name) { return name == "retroarch"_L1 ? u"/usr/bin/retroarch"_s : QString(); };
        place.flatpak = [](const QString &id) { return id == "org.ppsspp.PPSSPP"_L1; };
        place.cores = {m_dir.filePath(u"cores"_s)};
        const auto gba = consoles::launch(*consoles::find(u"gba"_s), u"/r/a.gba"_s, u"mgba"_s, place);
        QCOMPARE(gba.program, u"/usr/bin/retroarch"_s);
        QCOMPARE(gba.arguments, (QStringList{u"-f"_s, u"-L"_s, core, u"/r/a.gba"_s}));
        const auto psp = consoles::launch(*consoles::find(u"psp"_s), u"/r/my game.iso"_s, {}, place);
        QCOMPARE(psp.program, u"flatpak"_s);
        QCOMPARE(psp.arguments, (QStringList{u"run"_s, u"--filesystem=/r:ro"_s, u"org.ppsspp.PPSSPP"_s, u"--fullscreen"_s, u"/r/my game.iso"_s}));
        QVERIFY(!consoles::launch(*consoles::find(u"snes"_s), u"/r/a.sfc"_s, {}, place).ok());
        QCOMPARE(consoles::available(*consoles::find(u"gba"_s), place), QStringList{u"retroarch"_s});
    }

    void collectsTheLibrary()
    {
        write(u"Roms/PSP/disc.iso"_s, iso("Real Title", "\x89PNG"));
        write(u"Roms/GBA/Orbit_Neun (Europe) [!].gba"_s, "x");
        write(u"Roms/GBA/covers/Orbit_Neun (Europe) [!].png"_s, "x");
        write(u"Roms/GBA/save.sav"_s, "x");
        write(u"Roms/SNES/Legend, The.sfc"_s, "x");
        const auto games = Games::scan({m_dir.filePath(u"Roms"_s)}, m_dir.filePath(u"cache"_s));
        QCOMPARE(games.size(), 3);
        QHash<QString, Games::Found> byConsole;
        for (const auto &game : games) {
            byConsole.insert(game.console, game);
        }
        QCOMPARE(byConsole[u"psp"_s].title, u"Real Title"_s);
        QVERIFY(byConsole[u"psp"_s].cover.startsWith(m_dir.filePath(u"cache"_s)));
        QCOMPARE(byConsole[u"gba"_s].title, u"Orbit Neun"_s);
        QVERIFY(byConsole[u"gba"_s].cover.endsWith("covers/Orbit_Neun (Europe) [!].png"_L1));
        QCOMPARE(byConsole[u"snes"_s].title, u"The Legend"_s);
    }
};

QTEST_GUILESS_MAIN(GamesTest)
#include "games_test.moc"
