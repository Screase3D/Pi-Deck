#include "consoles.h"
#include "cores.h"
#include "covers.h"
#include "discs.h"
#include "emulators.h"
#include "games.h"

#include <QDir>
#include <QFile>
#include <QProcess>
#include <QSignalSpy>
#include <QStandardPaths>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTemporaryDir>
#include <QTest>
#include <QtEndian>
#include <csignal>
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

/// An archive with one packed file, as the server of RetroArch hands them out.
QByteArray zip(const QByteArray &name, const QByteArray &data)
{
    QByteArray packed(data.size() + 1024, '\0');
    z_stream stream = {};
    deflateInit2(&stream, 9, Z_DEFLATED, -15, 8, Z_DEFAULT_STRATEGY);
    stream.next_in = reinterpret_cast<Bytef *>(const_cast<char *>(data.constData()));
    stream.avail_in = uInt(data.size());
    stream.next_out = reinterpret_cast<Bytef *>(packed.data());
    stream.avail_out = uInt(packed.size());
    deflate(&stream, Z_FINISH);
    packed.truncate(packed.size() - qsizetype(stream.avail_out));
    deflateEnd(&stream);
    const auto check = quint32(crc32(0, reinterpret_cast<const Bytef *>(data.constData()), uInt(data.size())));
    const auto common = le<quint16>(0) + le<quint16>(8) + le<quint32>(0) + le(check) + le(quint32(packed.size()))
        + le(quint32(data.size())) + le(quint16(name.size())) + le<quint16>(0);
    const auto file = "PK\3\4" + le<quint16>(20) + common + name + packed;
    const auto entry = "PK\1\2" + le<quint16>(20) + le<quint16>(20) + common + QByteArray(14, '\0') + name;
    return file + entry + "PK\5\6" + QByteArray(4, '\0') + le<quint16>(1) + le<quint16>(1) + le(quint32(entry.size()))
        + le(quint32(file.size())) + le<quint16>(0);
}

QByteArray library()
{
    auto data = QByteArray("\177ELF\2\1\1").leftJustified(5000, '\0');
    data.replace(16, 4, le<quint16>(3) + le(quint16(cores::processor() == "aarch64"_L1 ? 0xb7 : 0x3e)));
    return data;
}

/// `T` for a process that stands still.
char stateOf(qint64 process)
{
    QFile file(u"/proc/%1/stat"_s.arg(process));
    if (!file.open(QIODevice::ReadOnly)) {
        return '-';
    }
    const auto text = file.readAll();
    return text.at(text.lastIndexOf(')') + 2);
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

    void changesOnlyItsOwnLines()
    {
        const settings::Wish size{u"Graphics"_s, u"InternalResolution"_s, u"2"_s};
        const settings::Wish full{u"Graphics"_s, u"FullScreen"_s, u"True"_s};
        const settings::Wish touch{u"Control"_s, u"ShowTouchControls"_s, u"False"_s};
        const QByteArray ini("[General]\nInternalResolution = 7\n; InternalResolution = 8\n\n[Graphics]\nInternalResolution = 0\nVerticalSync = True\n\n[Sound]\nEnable = True\n");
        const auto fresh = settings::write(ini, {size, full, touch}, settings::Style::Plain);
        QCOMPARE(fresh, QByteArray("[General]\nInternalResolution = 7\n; InternalResolution = 8\n\n[Graphics]\nInternalResolution = 2\nVerticalSync = True\nFullScreen = True\n\n[Sound]\nEnable = True\n\n[Control]\nShowTouchControls = False\n"));
        QCOMPARE(settings::read(fresh, size), u"2"_s);
        QVERIFY(settings::read(ini, full).isNull());
        auto gone = full;
        gone.value = QString();
        QVERIFY(settings::read(settings::write(fresh, {gone}, settings::Style::Plain), full).isNull());

        const settings::Wish save{{}, u"savestate_auto_save"_s, u"true"_s};
        QCOMPARE(settings::write("a = \"1\"\nsavestate_auto_save = \"false\"\nb = \"\"\n", {save}, settings::Style::Quoted), QByteArray("a = \"1\"\nsavestate_auto_save = \"true\"\nb = \"\"\n"));
        QCOMPARE(settings::write("a = \"1\"\n", {save}, settings::Style::Quoted), QByteArray("a = \"1\"\nsavestate_auto_save = \"true\"\n"));
        QCOMPARE(settings::read("b = \"\"", {{}, u"b"_s, {}}), u""_s);
        QVERIFY(!settings::read("b = \"\"", {{}, u"b"_s, {}}).isNull());
    }

    void unpacksOnlyWhatIsWhole()
    {
        const auto core = library();
        const auto archive = zip("mgba_libretro.so", core);
        QCOMPARE(cores::unpack(archive, "mgba_libretro.so"), core);
        QVERIFY(cores::isLibrary(core));
        QVERIFY(!cores::isLibrary("<html>"));
        QVERIFY(cores::unpack(archive, "other.so").isEmpty());
        QVERIFY(cores::unpack("<html>", "mgba_libretro.so").isEmpty());
        for (qsizetype i = 0; i < archive.size(); ++i) {
            auto broken = archive;
            broken[i] = char(broken[i] ^ 0x41);
            const auto got = cores::unpack(broken, "mgba_libretro.so");
            QVERIFY(got.isEmpty() || got == core);
            cores::unpack(archive.first(i), "mgba_libretro.so");
        }
    }

    void standsStillWithItsChildren()
    {
        QTemporaryDir runtime;
        qputenv("XDG_RUNTIME_DIR", runtime.path().toUtf8());
        QFile::setPermissions(runtime.path(), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        auto *games = Games::create(nullptr, nullptr);
        QSignalSpy ended(games, &Games::finished);
        const consoles::Launch launch{u"/bin/sh"_s, {u"-c"_s, u"sleep 60 & wait"_s}, u"test"_s, u"test"_s};
        QVERIFY(games->run(launch, {{u"path"_s, u"/r/a"_s}, {u"title"_s, u"A"_s}}, u"/"_s));
        qint64 shell = 0;
        const auto mine = Games::family(QCoreApplication::applicationPid());
        // Started apart from this one, so it is found by what it runs.
        QVERIFY(mine.contains(QCoreApplication::applicationPid()));
        QTRY_VERIFY([&shell] {
            const auto all = Games::family(1) + Games::family(QCoreApplication::applicationPid());
            for (const auto id : all) {
                QFile file(u"/proc/%1/cmdline"_s.arg(id));
                if (file.open(QIODevice::ReadOnly) && file.readAll().startsWith(QByteArray("/bin/sh\0-c\0sleep 60", 19))) {
                    shell = id;
                }
            }
            return shell > 0 && Games::family(shell).size() == 2;
        }());
        const auto child = Games::family(shell).last();
        games->setPaused(true);
        QTRY_COMPARE(stateOf(shell), 'T');
        QTRY_COMPARE(stateOf(child), 'T');
        games->setPaused(false);
        QTRY_VERIFY(stateOf(shell) == 'S' && stateOf(child) == 'S');
        QVERIFY(!QFile::exists(runtime.filePath(u"pideck-paused"_s)));
        games->setPaused(true);
        QTRY_COMPARE(stateOf(child), 'T');
        ::kill(pid_t(shell), SIGKILL);
        QTRY_COMPARE(ended.size(), 1);
        QVERIFY(!games->paused());
        QTRY_COMPARE(stateOf(child), 'S');
        ::kill(pid_t(child), SIGKILL);
    }

    void fetchesACore()
    {
        const auto bin = QFileInfo(write(u"bin/retroarch"_s, "#!/bin/sh\n")).path();
        QFile::setPermissions(bin + u"/retroarch"_s, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        qputenv("PATH", bin.toUtf8() + ':' + qgetenv("PATH"));
        qputenv("XDG_CONFIG_HOME", m_dir.filePath(u"config"_s).toUtf8());
        qputenv("XDG_DATA_HOME", m_dir.filePath(u"data"_s).toUtf8());
        QTcpServer server;
        QVERIFY(server.listen(QHostAddress::LocalHost));
        qputenv("PIDECK_CORES", u"http://127.0.0.1:%1"_s.arg(server.serverPort()).toUtf8());
        QStringList asked;
        connect(&server, &QTcpServer::newConnection, this, [&server, &asked] {
            auto *socket = server.nextPendingConnection();
            connect(socket, &QTcpSocket::readyRead, socket, [socket, &asked] {
                const auto name = socket->readAll().split(' ').value(1);
                asked << QString::fromLatin1(name);
                const bool there = name == "/vbam_libretro.so.zip";
                const auto body = there ? zip("vbam_libretro.so", library()) : QByteArray("no");
                socket->write(QByteArray(there ? "HTTP/1.1 200 OK" : "HTTP/1.1 404 Not Found") + "\r\nConnection: close\r\nContent-Length: "
                              + QByteArray::number(body.size()) + "\r\n\r\n" + body);
                socket->disconnectFromHost();
            });
        });
        auto *emulators = Emulators::create(nullptr, nullptr);
        QSignalSpy fetched(emulators, &Emulators::fetched);
        QSignalSpy failed(emulators, &Emulators::fetchFailed);
        QVERIFY(emulators->canFetch(u"gba"_s));
        emulators->fetch(u"gba"_s);
        QTRY_COMPARE(fetched.size(), 1);
        QCOMPARE(asked, (QStringList{u"/mgba_libretro.so.zip"_s, u"/vbam_libretro.so.zip"_s}));
        QVERIFY(QFile::exists(m_dir.filePath(u"config/retroarch/cores/vbam_libretro.so"_s)));
        QVERIFY(consoles::launch(*consoles::find(u"gba"_s), u"/r/a.gba"_s, {}, Games::place()).ok());
        emulators->fetch(u"gg"_s);
        QTRY_COMPARE(failed.size(), 1);
        QCOMPARE(failed.first().value(1).toString(), u"missing"_s);

        // Fits it and brings the old settings back.
        const auto file = m_dir.filePath(u"config/retroarch/retroarch.cfg"_s);
        emulators->refresh();
        QTRY_COMPARE(emulators->list().value(0).toMap().value(u"state"_s).toString(), u"new"_s);
        const QByteArray before("autosave_interval = \"0\"\nvideo_fullscreen = \"true\"\n");
        write(u"config/retroarch/retroarch.cfg"_s, before);
        QSignalSpy fitted(emulators, &Emulators::fitted);
        const auto read = [&file] {
            QFile one(file);
            return one.open(QIODevice::ReadOnly) ? one.readAll() : QByteArray();
        };
        emulators->fit(u"retroarch"_s, true);
        QTRY_COMPARE(fitted.size(), 1);
        QCOMPARE(fitted.first().value(2).toString(), QString());
        QVERIFY(read().contains("autosave_interval = \"30\"") && read().contains("savestate_auto_load = \"true\""));
        QTRY_COMPARE(emulators->list().value(0).toMap().value(u"state"_s).toString(), u"fitted"_s);
        // One was changed by hand. Set again, the way back still leads to the
        // beginning.
        QFile one(file);
        const auto changed = read().replace("autosave_interval = \"30\"", "autosave_interval = \"99\"");
        QVERIFY(one.open(QIODevice::WriteOnly) && one.write(changed) == changed.size());
        one.close();
        emulators->fit(u"retroarch"_s, true);
        QTRY_COMPARE(fitted.size(), 2);
        emulators->fit(u"retroarch"_s, false);
        QTRY_COMPARE(fitted.size(), 3);
        QVERIFY(read().contains("autosave_interval = \"99\""));
        QVERIFY(!read().contains("savestate_auto_load = \"true\""));
    }

    void findsEverythingThatBelongsToAGame()
    {
        write(u"disc/a (1).bin"_s, "x");
        write(u"disc/b.bin"_s, "x");
        write(u"disc/other.bin"_s, "x");
        write(u"secret.bin"_s, "x");
        const auto cue = write(u"disc/game.cue"_s, "FILE \"a (1).bin\" BINARY\r\n  TRACK 01 MODE2/2352\r\nFILE b.bin BINARY\r\nFILE \"../secret.bin\" BINARY\r\nFILE gone.bin BINARY\r\n");
        const auto list = write(u"disc/game.m3u"_s, "# discs\ngame.cue\ngame.m3u\n");
        const auto name = [this](const QString &file) { return m_dir.filePath(u"disc/"_s + file); };
        QCOMPARE(Games::filesOf(cue), (QStringList{cue, name(u"a (1).bin"_s), name(u"b.bin"_s)}));
        QCOMPARE(Games::filesOf(list), (QStringList{list, cue, name(u"a (1).bin"_s), name(u"b.bin"_s)}));
        write(u"disc/track01.raw"_s, "x");
        const auto gdi = write(u"disc/game.gdi"_s, "3\n1 0 4 2352 track01.raw 0\n2 600 0 2352 \"b.bin\" 0\n");
        QCOMPARE(Games::filesOf(gdi), (QStringList{gdi, name(u"track01.raw"_s), name(u"b.bin"_s)}));
        write(u"home/psp/x"_s, "x");
        QCOMPARE(Games::folderOf(u"psp"_s, m_dir.filePath(u"home"_s)), m_dir.filePath(u"home/psp"_s));
        QCOMPARE(Games::folderOf(u"gba"_s, m_dir.filePath(u"home"_s)), m_dir.filePath(u"home/GBA"_s));
    }

    void knowsWhatTheServerCallsThem()
    {
        QCOMPARE(Covers::names(u"Karts & Co (Europe)"_s, u"Karts & Co"_s).first(), u"Karts _ Co (Europe)"_s);
        const auto names = Covers::names(u"legend"_s, u"The Legend: Part 2"_s);
        QCOMPARE(names.value(1), u"Legend, The - Part 2 (Europe)"_s);
        QCOMPARE(names.last(), u"Legend, The - Part 2"_s);
        QCOMPARE(names.size(), 8);
        QCOMPARE(Covers::place(u"/c"_s, {u"/r/PSP/GAME/ULES1/EBOOT.PBP"_s, u"x"_s, u"psp"_s, {}}), u"/c/psp/ULES1.png"_s);
    }

    void fetchesCovers()
    {
        write(u"Library/GBA/Orbit (Europe).gba"_s, "x");
        write(u"Library/GBA/unknown.gba"_s, "x");
        write(u"Library/SNES/Bees.sfc"_s, "x");
        write(u"Library/SNES/Bees.png"_s, "x");
        qputenv("XDG_CACHE_HOME", m_dir.filePath(u"cache2"_s).toUtf8());
        QTcpServer server;
        QVERIFY(server.listen(QHostAddress::LocalHost));
        qputenv("PIDECK_COVERS", u"http://127.0.0.1:%1"_s.arg(server.serverPort()).toUtf8());
        QByteArrayList asked;
        connect(&server, &QTcpServer::newConnection, this, [&server, &asked] {
            auto *socket = server.nextPendingConnection();
            connect(socket, &QTcpSocket::readyRead, socket, [socket, &asked] {
                asked << socket->readAll().split(' ').value(1);
                const bool there = asked.last() == "/Nintendo%20-%20Game%20Boy%20Advance/Named_Boxarts/Orbit%20%28Europe%29.png";
                socket->write(there ? "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 6\r\n\r\n\x89PNG.."
                                    : "HTTP/1.1 404 Not Found\r\nConnection: close\r\nContent-Length: 0\r\n\r\n");
                socket->disconnectFromHost();
            });
        });
        auto *games = Games::create(nullptr, nullptr);
        auto *covers = Covers::create(nullptr, nullptr);
        QSignalSpy finished(covers, &Covers::finished);
        games->setFolders({m_dir.filePath(u"Library"_s)});
        QTRY_COMPARE(games->list().size(), 3);
        QTRY_COMPARE(covers->missing(), 2);
        // Nobody is asked without the user.
        QTest::qWait(100);
        QVERIFY(asked.isEmpty());
        covers->setOn(true);
        QTRY_COMPARE(finished.size(), 1);
        QCOMPARE(finished.first().value(0).toInt(), 1);
        QCOMPARE(covers->there(), 2);
        QCOMPARE(covers->missing(), 1);
        QVERIFY(QFile::exists(m_dir.filePath(u"data/pideck/covers/gba/Orbit (Europe).png"_s)));
        QVERIFY(!asked.join(' ').contains("Bees"));
        // What was not found is not asked for again.
        const auto before = asked.size();
        games->refresh();
        QTest::qWait(200);
        QCOMPARE(asked.size(), before);
        covers->again();
        QTRY_COMPARE(finished.size(), 2);
        QVERIFY(asked.size() > before);
    }
};

QTEST_GUILESS_MAIN(GamesTest)
#include "games_test.moc"
