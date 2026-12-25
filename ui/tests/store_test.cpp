// What the pages about programs know, and from whom.
#include "flathub.h"
#include "shelf.h"
#include "store.h"

#include <QSignalSpy>
#include <QTemporaryDir>
#include <QTest>

using namespace Qt::StringLiterals;

class StoreTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void takesOnlyWhatRunsHere()
    {
        const auto answer = hits({hit("org.example.Skizze", "Skizze"), hit("org.example.Nur", "Nur", R"(["x86_64"])")});
        const auto programs = shelf::readHits(answer, u"aarch64"_s);
        QCOMPARE(names(programs), QStringList{u"Skizze"_s});
        QCOMPARE(picks(programs.first()), QStringList{u"flatpak:org.example.Skizze"_s});
        QVERIFY(shelf::readHits("<html>", u"aarch64"_s).isEmpty());
        QVERIFY(shelf::readHits(R"({"hits":[{"app_id":"org.example.X","name":"X","type":"addon","arches":["aarch64"]}]})", u"aarch64"_s).isEmpty());
    }

    void readsAboutOneProgram()
    {
        const auto program = shelf::readSheet(sheet);
        // Nothing that would load or lead somewhere.
        QCOMPARE(program.value(u"text"_s).toString(), u"<p>Mit Links und Bildern &amp; mehr.</p>x<ul><li>Ebenen</li></ul>"_s);
        QCOMPARE(program.value(u"home"_s).toString(), QString());
        const auto pictures = program.value(u"pictures"_s).toList();
        QCOMPARE(pictures.size(), 1);
        QCOMPARE(pictures.first().toMap().value(u"small"_s).toString(), u"https://dl.example.org/752.png"_s);
        QCOMPARE(pictures.first().toMap().value(u"large"_s).toString(), u"https://dl.example.org/1248.png"_s);
        const auto source = program.value(u"sources"_s).toList().first().toMap();
        QCOMPARE(source.value(u"version"_s).toString(), u"5.1"_s);
        QVERIFY(source.value(u"verified"_s).toBool());
        QVERIFY(shelf::readSheet(R"({"detail":"App not found"})").isEmpty());

        const auto size = shelf::readSize(R"({"arches":["x86_64","aarch64"],"download_size":269089897,"installed_size":642954752})", u"aarch64"_s);
        QCOMPARE(size.value(u"disk"_s).toDouble(), 642954752.0);
        QVERIFY(shelf::readSize(R"({"arches":["x86_64"],"download_size":1})", u"aarch64"_s).isEmpty());
    }

    void bracketsStayBrackets()
    {
        QCOMPARE(shelf::plain(u"a < b and <3 <P class='x'>c</P>"_s), u"a &lt; b and &lt;3 <p>c</p>"_s);
        QCOMPARE(shelf::plain(u"<!-- <p>gone</p> --><b\n>d</b>"_s), u"<b>d</b>"_s);
    }

    void putsTheSameProgramsTogether()
    {
        const auto debian = [](const QString &id, const QString &name, const QString &package) {
            return QVariantMap{{u"id"_s, id}, {u"name"_s, name}, {u"sources"_s, QVariantList{QVariantMap{{u"pick"_s, u"apt:"_s + package}}}}};
        };
        const QVariantList own{debian(u"org.example.Other"_s, u"Skizzenbuch"_s, u"skizzenbuch"_s), debian(u"skizze.desktop"_s, u"Skizze"_s, u"skizze"_s)};
        const auto others = shelf::readHits(hits({hit("org.example.Malen", "Malen"), hit("org.example.Skizze", "Skizze")}), u"aarch64"_s);
        const auto all = shelf::merge(own, others, u"Skizze"_s);
        QCOMPARE(names(all), QStringList({u"Skizze"_s, u"Skizzenbuch"_s, u"Malen"_s}));
        QCOMPARE(picks(all.first()), QStringList({u"apt:skizze"_s, u"flatpak:org.example.Skizze"_s}));
        // What came late moves nothing.
        const auto late = shelf::append(own, others);
        QCOMPARE(names(late), QStringList({u"Skizzenbuch"_s, u"Skizze"_s, u"Malen"_s}));
        QCOMPARE(picks(late.at(1)), QStringList({u"apt:skizze"_s, u"flatpak:org.example.Skizze"_s}));
    }

    void readsWhatAptSays()
    {
        const auto found = shelf::readPackages(u"libtop1 - parts of it\nbtop - monitor of resources\ntop-tools-doc - words\nhtop - interactive - processes\ntopp - something\nskizze - drawn already\n"_s,
                                               u"top"_s, {u"skizze"_s}, 3);
        QCOMPARE(names(found), QStringList({u"topp"_s, u"btop"_s, u"htop"_s}));
        QCOMPARE(found.last().toMap().value(u"about"_s).toString(), u"interactive - processes"_s);

        const auto package = shelf::readPackage(
            u"Package: skizze\nVersion: 1:2.4.1+dfsg-3+b1\nInstalled-Size: 2048\nDepends: libc6\nDescription-de: Zeichnen\n Erste <Zeile>\n geht weiter.\n .\n  * Punkt\nDescription-md5: 1\nHomepage: https://example.org\nSize: 1000\n\nPackage: other\nVersion: 9\n"_s);
        QCOMPARE(package.value(u"version"_s).toString(), u"2.4.1"_s);
        QCOMPARE(package.value(u"disk"_s).toDouble(), 2048.0 * 1024);
        QCOMPARE(package.value(u"download"_s).toDouble(), 1000.0);
        QCOMPARE(package.value(u"about"_s).toString(), u"Zeichnen"_s);
        QCOMPARE(package.value(u"text"_s).toString(), u"<p>Erste &lt;Zeile&gt; geht weiter.</p><p><br>* Punkt</p>"_s);

        const auto there = shelf::readInstalled("Package: a\nStatus: install ok installed\nVersion: 1\n\nPackage: b\nStatus: deinstall ok config-files\n\nPackage: c\nStatus: install ok installed\n");
        QCOMPARE(there, QSet<QString>({u"apt:a"_s, u"apt:c"_s}));
    }

    void readsTheDescriptionsOfDebian()
    {
        QTemporaryDir cache;
        Shelf shelf;
        shelf.useOnly(QStringLiteral(APPSTREAM), cache.path());
        QSignalSpy opened(&shelf, &Shelf::opened);
        QSignalSpy browsed(&shelf, &Shelf::browsed);
        QSignalSpy found(&shelf, &Shelf::found);
        QSignalSpy described(&shelf, &Shelf::described);
        shelf.open(u"de"_s);
        // Fonts are no programs.
        QCOMPARE(opened.takeFirst().value(0).toInt(), 3);
        shelf.browse(1, {u"Game"_s});
        QCOMPARE(names(browsed.takeFirst().value(1).toList()), QStringList({u"Bergwerk"_s, u"Kartenhaus"_s}));
        shelf.search(2, u"skizze"_s);
        const auto programs = found.takeFirst().value(1).toList();
        QCOMPARE(names(programs), QStringList{u"Skizze"_s});
        QCOMPARE(programs.first().toMap().value(u"about"_s).toString(), u"Zeichnen mit Stift und Finger"_s);
        QCOMPARE(programs.first().toMap().value(u"icon"_s).toString(), u"https://media.example.org/pool/org/example/Skizze/1/icons/128x128/skizze_skizze.png"_s);
        // By package, and by the name Flathub has for it.
        shelf.describe(3, u"apt:skizze"_s, {});
        shelf.describe(4, {}, u"org.example.Skizze"_s);
        QCOMPARE(described.size(), 2);
        QCOMPARE(described.at(0).at(1), described.at(1).at(1));
        const auto sheet = described.takeFirst().value(1).toMap();
        QCOMPARE(sheet.value(u"text"_s).toString(), u"<p>Für <i>schnelle</i> Zeichnungen.</p> <ul><li>Ebenen</li></ul>"_s);
        QVERIFY(sheet.value(u"free"_s).toBool());
        const auto picture = sheet.value(u"pictures"_s).toList().value(0).toMap();
        QVERIFY(picture.value(u"small"_s).toString().endsWith("image-1_752x423.png"_L1));
        QVERIFY(picture.value(u"large"_s).toString().endsWith("image-1_1248x702.png"_L1));
        described.clear();
        shelf.describe(5, u"apt:nothing"_s, {});
        QVERIFY(described.takeFirst().value(1).toMap().isEmpty());
    }

    /// Everything together, with a Flathub of our own.
    void looksInBothPlaces()
    {
        Flathub flathub;
        const auto here = shelf::architecture().toLatin1();
        const auto arches = "[\"" + here + "\"]";
        flathub.answers = {
            {"/collection/category/game", hits({hit("org.example.Turm", "Turm", arches, 5), hit("org.example.Burg", "Burg", arches, 9)})},
            {"/search", hits({hit("org.example.Skizze", "Skizze", arches), hit("org.example.Skizzenblock", "Skizzenblock", arches)})},
            {"/appstream/org.example.Skizze", sheet},
            {"/summary/org.example.Skizze", R"({"arches":)" + arches + R"(,"download_size":5000,"installed_size":9000})"},
        };
        QTemporaryDir cache;
        auto *store = Store::create(nullptr, nullptr);
        store->useServer(flathub.address());
        store->shelf()->useOnly(QStringLiteral(APPSTREAM), cache.path());
        store->look();
        QTRY_COMPARE(store->known(), 3);

        store->browse(u"games"_s);
        QTRY_COMPARE(store->shelves().size(), 2);
        QCOMPARE(names(store->shelves().at(0).toMap().value(u"programs"_s).toList()), QStringList({u"Burg"_s, u"Turm"_s}));
        QCOMPARE(names(store->shelves().at(1).toMap().value(u"programs"_s).toList()), QStringList({u"Bergwerk"_s, u"Kartenhaus"_s}));
        // Going back asks nobody again.
        const auto before = flathub.asked.size();
        store->browse(u"games"_s);
        QCOMPARE(store->shelves().size(), 1);
        QTRY_COMPARE(store->shelves().size(), 2);
        QCOMPARE(flathub.asked.size(), before);

        store->search(u"sk"_s);
        store->search(u"skizze"_s);
        QTRY_COMPARE(store->words(), u"skizze"_s);
        QTRY_VERIFY(!store->busy());
        QVERIFY(flathub.body.contains(R"("query":"skizze")"));
        QVERIFY(flathub.body.contains(here));
        QCOMPARE(names(store->found()), QStringList({u"Skizze"_s, u"Skizzenblock"_s}));
        QCOMPARE(picks(store->found().first()), QStringList({u"apt:skizze"_s, u"flatpak:org.example.Skizze"_s}));
        QCOMPARE(store->nameOf(u"flatpak:org.example.Skizze"_s), u"Skizze"_s);
        QCOMPARE(store->nameOf(u"flatpak:org.example.Fremd"_s), u"Fremd"_s);
        QCOMPARE(store->nameOf(u"apt:fremd"_s), u"fremd"_s);

        // Only Debian is known here, Flathub is found by its name.
        store->open({{u"id"_s, u"skizze"_s}, {u"name"_s, u"Skizze"_s}, {u"sources"_s, QVariantList{QVariantMap{{u"pick"_s, u"apt:skizze"_s}}}}});
        QTRY_VERIFY(store->sheet().value(u"ready"_s).toBool());
        QCOMPARE(picks(store->sheet()), QStringList({u"apt:skizze"_s, u"flatpak:org.example.Skizze"_s}));
        QCOMPARE(store->sheet().value(u"sources"_s).toList().last().toMap().value(u"disk"_s).toDouble(), 9000.0);
        QCOMPARE(store->sheet().value(u"pictures"_s).toList().size(), 1);
        store->close();
        QVERIFY(store->sheet().isEmpty());

        // Without Flathub there is still Debian.
        QVERIFY(!store->offline());
        flathub.close();
        store->browse(u"office"_s);
        QTRY_VERIFY(store->offline());
        QTRY_COMPARE(store->shelves().size(), 1);
        store->search(u"karten"_s);
        QTRY_COMPARE(names(store->found()), QStringList{u"Kartenhaus"_s});
        store->search({});
        QVERIFY(store->found().isEmpty());
    }

    /// Asks the real one, only where that is wanted.
    void flathubStillAnswers()
    {
        if (!qEnvironmentVariableIsSet("PIDECK_LIVE")) {
            QSKIP("set PIDECK_LIVE to ask the real one");
        }
        auto *store = Store::create(nullptr, nullptr);
        store->useServer(u"https://flathub.org/api/v2"_s);
        store->browse(u"new"_s);
        QTRY_COMPARE_WITH_TIMEOUT(store->shelves().size(), 3, 30000);
        store->browse(u"games"_s);
        QTRY_VERIFY_WITH_TIMEOUT(!store->shelves().isEmpty(), 30000);
        QVERIFY(store->shelves().first().toMap().value(u"programs"_s).toList().size() > 10);
        store->search(u"krita"_s);
        QTRY_VERIFY_WITH_TIMEOUT(names(store->found()).contains(u"Krita"_s), 30000);
        store->open(store->found().first().toMap());
        QTRY_VERIFY_WITH_TIMEOUT(store->sheet().value(u"ready"_s).toBool(), 30000);
        QVERIFY(!store->sheet().value(u"pictures"_s).toList().isEmpty());
        QVERIFY(store->sheet().value(u"sources"_s).toList().last().toMap().value(u"disk"_s).toDouble() > 1e6);
    }
};

QTEST_GUILESS_MAIN(StoreTest)
#include "store_test.moc"
