#include "launcher.h"
#include "mimeapps.h"

#include <QDir>
#include <QFile>
#include <QTemporaryDir>
#include <QTest>

using namespace Qt::StringLiterals;

class LauncherTest : public QObject
{
    Q_OBJECT

private:
    QTemporaryDir m_dir;
    const launcher::Place m_place{.dataDirs = {}, .language = u"en"_s, .desktops = {}};

    QString write(const QString &name, const QByteArray &text)
    {
        const auto path = m_dir.filePath(name);
        QDir().mkpath(QFileInfo(path).path());
        QFile file(path);
        if (!file.open(QIODevice::WriteOnly)) {
            qFatal("could not write %s", qPrintable(path));
        }
        file.write(text);
        return path;
    }

private Q_SLOTS:
    void splitsCommands_data()
    {
        QTest::addColumn<QString>("exec");
        QTest::addColumn<QStringList>("words");
        QTest::newRow("plain") << u"ppsspp"_s << QStringList{u"ppsspp"_s};
        QTest::newRow("file codes are dropped") << u"chromium %U --new"_s << QStringList{u"chromium"_s, u"--new"_s};
        QTest::newRow("quotes") << u"\"/opt/My App/run\" \"a b\""_s << QStringList{u"/opt/My App/run"_s, u"a b"_s};
        QTest::newRow("escapes in quotes") << u"sh \"say \\\\\"hi\\\\\"\""_s << QStringList{u"sh"_s, u"say \"hi\""_s};
        QTest::newRow("percent") << u"a 100%%"_s << QStringList{u"a"_s, u"100%"_s};
        QTest::newRow("name") << u"a %c"_s << QStringList{u"a"_s, u"My Name"_s};
        QTest::newRow("empty argument") << u"a \"\""_s << QStringList{u"a"_s, u""_s};
        QTest::newRow("no shell") << u"a; rm $HOME"_s << QStringList{u"a;"_s, u"rm"_s, u"$HOME"_s};
        QTest::newRow("wine") << uR"(env WINEPREFIX="/home/me/.wine" wine C:\\\\ProgramData\\\\Start\\ Menu\\\\Pad.lnk)"_s
                              << QStringList{u"env"_s, u"WINEPREFIX=/home/me/.wine"_s, u"wine"_s, uR"(C:\ProgramData\Start Menu\Pad.lnk)"_s};
        QTest::newRow("open quote") << u"a \"b"_s << QStringList{};
    }
    void splitsCommands()
    {
        QFETCH(QString, exec);
        QFETCH(QStringList, words);
        QCOMPARE(launcher::splitExec(exec, u"My Name"_s, u"/x.desktop"_s), words);
    }

    void putsFilesIntoCommands()
    {
        const QStringList files{u"/a b"_s, u"/c"_s};
        const auto split = [&files](const QString &exec) { return launcher::splitExec(exec, {}, {}, files); };
        QCOMPARE(split(u"vlc %U --play"_s), (QStringList{u"vlc"_s, u"/a b"_s, u"/c"_s, u"--play"_s}));
        QCOMPARE(split(u"mpv --file=%f"_s), (QStringList{u"mpv"_s, u"--file=/a b"_s}));
        QCOMPARE(split(u"nano"_s), (QStringList{u"nano"_s, u"/a b"_s, u"/c"_s}));
    }

    void keepsDefaultPrograms()
    {
        const auto file = write(u"config/mimeapps.list"_s,
                                "[Added Associations]\ntext/plain=a.desktop;\n\n[Default Applications]\n"
                                "text/plain=kate.desktop;vim.desktop\nimage/png=gwenview.desktop\n");
        QCOMPARE(mimeapps::chosen(u"text/plain"_s, {file}), (QStringList{u"kate"_s, u"vim"_s}));
        const auto text = mimeapps::with(u"[Added Associations]\ntext/plain=a.desktop;\n\n[Default Applications]\n"
                                         "text/plain=kate.desktop\nimage/png=gwenview.desktop\n"_s,
                                         {u"text/plain"_s, u"text/css"_s}, u"code"_s);
        QCOMPARE(text, u"[Added Associations]\ntext/plain=a.desktop;\n\n[Default Applications]\ntext/plain=code.desktop\n"
                       "text/css=code.desktop\nimage/png=gwenview.desktop\n"_s);
        QCOMPARE(mimeapps::with({}, {u"a/b"_s}, u"x"_s), u"[Default Applications]\na/b=x.desktop\n"_s);
        const auto files = mimeapps::files({u"/c"_s}, {u"/d"_s}, {u"KDE"_s});
        QCOMPARE(files.first(), u"/c/kde-mimeapps.list"_s);
        QCOMPARE(files.last(), u"/d/applications/mimeapps.list"_s);
    }

    void readsTranslatedEntries()
    {
        const auto file = write(u"applications/files.desktop"_s,
                                "[Desktop Entry]\nType=Application\nName=Files\nName[de]=Dateien\nExec=sh %U\n"
                                "Categories=Game;Utility;\n[Desktop Action New]\nName=New window\nExec=false\n");
        const auto program = launcher::read(file, {.dataDirs = {}, .language = u"de_DE"_s, .desktops = {}});
        QVERIFY(program);
        QCOMPARE(program->id, u"files"_s);
        QCOMPARE(program->name, u"Dateien"_s);
        QCOMPARE(program->command, QStringList{u"sh"_s});
        QVERIFY(program->game);
        QCOMPARE(launcher::read(file, {.dataDirs = {}, .language = u"en_US"_s, .desktops = {}})->name, u"Files"_s);
    }

    void skipsWhatCannotBeStarted()
    {
        const QByteArray head = "[Desktop Entry]\nType=Application\nName=X\n";
        QVERIFY(!launcher::read(write(u"a.desktop"_s, head + "Exec=sh\nNoDisplay=true\n"), m_place));
        QVERIFY(!launcher::read(write(u"b.desktop"_s, head + "Exec=no-such-program-here\n"), m_place));
        QVERIFY(!launcher::read(write(u"c.desktop"_s, head + "Exec=sh\nTryExec=no-such-program\n"), m_place));
        QVERIFY(!launcher::read(write(u"d.desktop"_s, "[Desktop Entry]\nType=Link\nName=X\nExec=sh\n"), m_place));
        QVERIFY(!launcher::read(m_dir.filePath(u"missing.desktop"_s), m_place));
    }

    void findsTheProgramOfAWindow()
    {
        Program files;
        files.id = u"org.kde.dolphin"_s;
        Program browser;
        browser.id = u"google-chrome"_s;
        browser.windowClass = u"Google-chrome"_s;
        const QList<Program> programs{files, browser};
        QCOMPARE(launcher::match(programs, u"google-chrome"_s, u"something-else"_s), 1);
        QCOMPARE(launcher::match(programs, u"Google-chrome"_s, u"Google-chrome"_s), 1);
        QCOMPARE(launcher::match(programs, {}, u"dolphin"_s), 0);
        QCOMPARE(launcher::match(programs, {}, u"org.kde.dolphin"_s), 0);
        QCOMPARE(launcher::match(programs, {}, u"xterm"_s), -1);
        QCOMPARE(launcher::match(programs, {}, {}), -1);
    }

    void scansInOrderAndLetsUsersOverride()
    {
        const QByteArray head = "[Desktop Entry]\nType=Application\nExec=sh\n";
        write(u"user/applications/zed.desktop"_s, head + "Name=Mine\n");
        write(u"system/applications/zed.desktop"_s, head + "Name=Theirs\n");
        write(u"system/applications/abc.desktop"_s, head + "Name=Abc\n");
        write(u"system/applications/org.ppsspp.PPSSPP.desktop"_s, head + "Name=PPSSPP\nIcon=ppsspp\n");
        write(u"system/applications/kde.desktop"_s, head + "Name=Kde\nOnlyShowIn=KDE;\n");
        write(u"system/applications/gnome.desktop"_s, head + "Name=Gnome\nOnlyShowIn=GNOME;\n");
        write(u"system/applications/other.desktop"_s, head + "Name=Other\nNotShowIn=XFCE;KDE;\n");
        write(u"user/applications/wine/Programs/Pad/Pad.desktop"_s, head + "Name=Pad\n");
        write(u"system/applications/io.github.screase3d.PiDeck.desktop"_s, head + "Name=Pi-Deck\n");
        const auto icon = write(u"system/icons/hicolor/scalable/apps/ppsspp.svg"_s, "<svg/>");
        const auto programs = launcher::scan({
            .dataDirs = {m_dir.filePath(u"user"_s), m_dir.filePath(u"system"_s)},
            .language = u"en"_s,
            .desktops = {u"KDE"_s},
        });
        QStringList names;
        for (const auto &p : programs) {
            names << p.name;
        }
        QCOMPARE(names, (QStringList{u"PPSSPP"_s, u"Abc"_s, u"Kde"_s, u"Mine"_s, u"Pad"_s}));
        QCOMPARE(programs.last().id, u"wine-Programs-Pad-Pad"_s);
        QCOMPARE(programs.first().icon, icon);
    }
};

QTEST_GUILESS_MAIN(LauncherTest)
#include "launcher_test.moc"
