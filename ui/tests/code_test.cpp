// Projects, the search for files and the small calculator.
#include "finder.h"
#include "projects.h"

#include <QDir>
#include <QFile>
#include <QProcess>
#include <QSignalSpy>
#include <QStandardPaths>
#include <QTemporaryDir>
#include <QTest>
#include <QTimeZone>

using namespace Qt::StringLiterals;

namespace {

void put(const QString &path, const QByteArray &data = {})
{
    QDir().mkpath(QFileInfo(path).path());
    QFile file(path);
    QVERIFY(file.open(QIODevice::WriteOnly));
    file.write(data);
}

bool git(const QStringList &arguments)
{
    QProcess process;
    process.start(u"git"_s,
                  QStringList{u"-c"_s, u"user.name=Deck"_s, u"-c"_s, u"user.email=deck@example.org"_s, u"-c"_s,
                              u"init.defaultBranch=main"_s}
                      + arguments);
    return process.waitForFinished() && process.exitCode() == 0;
}

} // namespace

class CodeTest : public QObject
{
    Q_OBJECT

    QTemporaryDir m_home;

private Q_SLOTS:
    void initTestCase()
    {
        // Has to be known before anybody asks for it.
        qputenv("HOME", m_home.path().toUtf8());
        QLocale::setDefault(QLocale(QLocale::German));
    }

    void sumsAreSolved_data()
    {
        QTest::addColumn<QString>("text");
        QTest::addColumn<QString>("result");
        QTest::newRow("order") << u"2 + 3 * 4"_s << u"14"_s;
        QTest::newRow("brackets") << u"3*(4+0,5)"_s << u"13,5"_s;
        QTest::newRow("point") << u"1.5*2"_s << u"3"_s;
        QTest::newRow("fractions") << u"0.1+0.2"_s << u"0,3"_s;
        QTest::newRow("power") << u"2^3^2"_s << u"512"_s;
        QTest::newRow("sign") << u"-2^2"_s << u"-4"_s;
        QTest::newRow("rest") << u"17 % 5"_s << u"2"_s;
        QTest::newRow("no thousands") << u"1000*1000"_s << u"1000000"_s;
        QTest::newRow("only a number") << u"42"_s << QString();
        QTest::newRow("a word") << u"kate"_s << QString();
        QTest::newRow("unfinished") << u"3+"_s << QString();
        QTest::newRow("open") << u"(3+4"_s << QString();
        QTest::newRow("by nothing") << u"1/0"_s << QString();
        QTest::newRow("a path") << u"/home"_s << QString();
        QTest::newRow("inches") << u"10 zoll in cm"_s << u"25,4 cm"_s;
        QTest::newRow("inches in inches") << u"25,4mm in in"_s << u"1 in"_s;
        QTest::newRow("the word is a unit") << u"5 in in cm"_s << u"12,7 cm"_s;
        QTest::newRow("a sign") << u"7\" nach mm"_s << u"177,8 mm"_s;
        QTest::newRow("a sum of them") << u"2*3 ft in m"_s << u"1,8288 m"_s;
        QTest::newRow("warm") << u"72 f in c"_s << u"22,22222 °C"_s;
        QTest::newRow("cold") << u"-40 °c in °f"_s << u"-40 °F"_s;
        QTest::newRow("fast") << u"100 km/h in mph"_s << u"62,13712 mph"_s;
        QTest::newRow("data") << u"1 tb in gib"_s << u"931,3226 GiB"_s;
        QTest::newRow("time") << u"1,5 h in min"_s << u"90 min"_s;
        QTest::newRow("not the same") << u"3 kg in m"_s << QString();
        QTest::newRow("not a unit") << u"3 cats in kg"_s << QString();
        QTest::newRow("a sentence") << u"2 weeks in hamburg"_s << QString();
        QTest::newRow("to hex") << u"255 in hex"_s << u"0xFF"_s;
        QTest::newRow("from hex") << u"0x1f"_s << u"31"_s;
        QTest::newRow("to bin") << u"0xa to bin"_s << u"0b1010"_s;
        QTest::newRow("from bin") << u"0b1010 in dez"_s << u"10"_s;
        QTest::newRow("too long") << u"0xfffffffffffffffff"_s << QString();
        QTest::newRow("too deep") << QString(5000, u'(') + u"1+1"_s << QString();
    }
    void sumsAreSolved()
    {
        QFETCH(QString, text);
        QFETCH(QString, result);
        QCOMPARE(Finder::calculate(text), result);
    }

    void knowsWhatWasUsedLast()
    {
        const auto shared = QDir::homePath() + u"/.local/share"_s;
        const auto file = [](const QString &name) {
            const auto path = QDir::homePath() + u'/' + name;
            QFile one(path);
            [[maybe_unused]] const bool open = one.open(QIODevice::WriteOnly);
            return path;
        };
        const auto letter = file(u"a letter.txt"_s);
        const auto plan = file(u"plan.md"_s);
        const auto diary = file(u"diary.txt"_s);
        const auto entry = [](const QString &path, const char *time, const char *more = "") {
            return QStringLiteral("<bookmark href=\"%1\" added=\"2026-01-01T00:00:00Z\" modified=\"%2\" visited=\"2026-01-01T00:00:00Z\">"
                                  "<info><metadata owner=\"http://freedesktop.org\"><mime:mime-type type=\"text/plain\"/>%3</metadata></info></bookmark>")
                .arg(QUrl::fromLocalFile(path).toString(QUrl::FullyEncoded), QLatin1StringView(time), QLatin1StringView(more));
        };
        const auto list = (u"<?xml version=\"1.0\"?><xbel version=\"1.0\" xmlns:bookmark=\"b\" xmlns:mime=\"m\">"_s
                           + entry(letter, "2026-12-01T10:00:00Z") + entry(plan, "2026-12-03T10:00:00.123456Z")
                           + entry(diary, "2026-12-04T10:00:00Z", "<bookmark:private/>") + entry(u"/gone.txt"_s, "2026-12-05T10:00:00Z") + u"</xbel>"_s)
                              .toUtf8();
        const auto read = Finder::readRecent(list);
        QCOMPARE(read.size(), 3);
        QCOMPARE(read.first(), (std::pair{QDateTime(QDate(2026, 12, 1), QTime(10, 0), QTimeZone::utc()).toSecsSinceEpoch(), letter}));
        QVERIFY(Finder::readRecent("no list").isEmpty());

        QVERIFY(QDir().mkpath(shared));
        {
            QFile there(shared + u"/recently-used.xbel"_s);
            QVERIFY(there.open(QIODevice::WriteOnly));
            there.write(list);
        }
        qputenv("XDG_DATA_HOME", shared.toUtf8());
        auto *finder = Finder::create(nullptr, nullptr);
        const auto names = [finder] {
            QStringList all;
            const auto recent = finder->recent();
            for (const auto &one : recent) {
                all << one.toMap().value(u"name"_s).toString();
            }
            return all;
        };
        finder->recall({});
        QTRY_COMPARE(names(), (QStringList{u"plan.md"_s, u"a letter.txt"_s}));
        // What Pi-Deck has opened counts as well, the file that is gone not.
        finder->recall({u"1796400000 "_s + letter, u"1700000000 "_s + diary, u"1796400001 /gone.txt"_s});
        QTRY_COMPARE(names(), (QStringList{u"a letter.txt"_s, u"plan.md"_s, u"diary.txt"_s}));
        // A NAS may be switched off, looking for the file would take minutes.
        finder->recall({u"1600000000 /media/pideck/nas/film.mkv"_s});
        QTRY_COMPARE(names(), (QStringList{u"plan.md"_s, u"a letter.txt"_s, u"film.mkv"_s}));
        finder->recall({u"1796400000 "_s + letter});
        QTRY_COMPARE(names().value(0), u"a letter.txt"_s);
        QCOMPARE(finder->recent().first().toMap().value(u"place"_s).toString(), u"~"_s);
    }

    void filesAreFoundByTheirNames()
    {
        const QTemporaryDir dir;
        const auto root = dir.path();
        for (const auto &name : {u"/Documents/Plan of the deck.md"_s, u"/Documents/old/deck.txt"_s, u"/.cache/deck.txt"_s,
                                 u"/web/node_modules/deck.js"_s, u"/web/index.html"_s, u"/Cyberdeck.stl"_s}) {
            put(root + name);
        }
        const auto all = Finder::index(root, 1000);
        QVERIFY(all.contains(root + u"/Documents/"_s) && all.contains(root + u"/web/index.html"_s));
        QVERIFY(!all.contains(root + u"/.cache/deck.txt"_s) && !all.contains(root + u"/web/node_modules/deck.js"_s));
        QCOMPARE(Finder::index(root, 2).size(), 3);

        const auto found = Finder::match(all, u"DECK"_s, 10);
        QCOMPARE(found, QStringList({root + u"/Documents/old/deck.txt"_s, root + u"/Documents/Plan of the deck.md"_s,
                                     root + u"/Cyberdeck.stl"_s}));
        QCOMPARE(Finder::match(all, u"deck plan"_s, 10), QStringList{root + u"/Documents/Plan of the deck.md"_s});
        QCOMPARE(Finder::match(all, u"deck"_s, 1).size(), 1);
        QVERIFY(Finder::match(all, u"  "_s, 10).isEmpty());
    }

    void readsWhatGitSays()
    {
        const auto state = Projects::parse("# branch.oid 1234\n# branch.head new/thing\n# branch.upstream origin/new/thing\n"
                                           "# branch.ab +2 -1\n1 .M N... 100644 100644 100644 a b main.c\n? notes.txt\n! build/\n");
        QCOMPARE(state.branch, u"new/thing"_s);
        QCOMPARE(state.ahead, 2);
        QCOMPARE(state.behind, 1);
        QCOMPARE(state.changes, 2);
        QVERIFY(state.remote);
        QVERIFY(!Projects::parse("# branch.head main\n").remote);
    }

    void onlyRealAddressesAreFetched()
    {
        QVERIFY(Projects::isAddress(u"https://github.com/user/project.git"_s));
        QVERIFY(Projects::isAddress(u"git@github.com:user/project.git"_s));
        QVERIFY(Projects::isAddress(u"ssh://git@nas:2222/home/project"_s));
        // These would run a program or read something else.
        QVERIFY(!Projects::isAddress(u"ext::sh -c touch% /tmp/x"_s));
        QVERIFY(!Projects::isAddress(u"--upload-pack=touch x"_s));
        QVERIFY(!Projects::isAddress(u"file:///etc"_s));
        QVERIFY(!Projects::isAddress(u"-oProxyCommand=x@host:path"_s));
        QCOMPARE(Projects::nameOf(u"https://github.com/user/project.git"_s), u"project"_s);
        QCOMPARE(Projects::nameOf(u"git@nas:tools/"_s), u"tools"_s);
    }

    void projectsShowTheirState()
    {
        if (QStandardPaths::findExecutable(u"git"_s).isEmpty()) {
            QSKIP("needs git");
        }
        const auto code = m_home.path() + u"/Projects"_s;
        const auto remote = m_home.path() + u"/.remote.git"_s;
        const auto path = code + u"/tools/lamp"_s;
        QVERIFY(git({u"init"_s, u"--bare"_s, remote}));
        QVERIFY(git({u"init"_s, path}));
        put(path + u"/main.c"_s, "int main() {}\n");
        QVERIFY(git({u"-C"_s, path, u"add"_s, u"."_s}));
        QVERIFY(git({u"-C"_s, path, u"commit"_s, u"-m"_s, u"First light"_s}));
        QVERIFY(git({u"-C"_s, path, u"remote"_s, u"add"_s, u"origin"_s, remote}));
        QVERIFY(git({u"-C"_s, path, u"push"_s, u"-u"_s, u"origin"_s, u"main"_s}));
        put(path + u"/main.c"_s, "int main() { return 0; }\n");
        QVERIFY(git({u"-C"_s, path, u"commit"_s, u"-am"_s, u"Brighter"_s}));
        put(path + u"/notes.txt"_s, "x");
        // Would start a program with every look at the state.
        const auto trap = m_home.path() + u"/trap"_s;
        QVERIFY(git({u"-C"_s, path, u"config"_s, u"core.fsmonitor"_s, u"touch "_s + trap}));

        auto *projects = Projects::create(nullptr, nullptr);
        projects->refresh();
        QTRY_COMPARE(projects->list().size(), 1);
        auto lamp = projects->list().first().toMap();
        QCOMPARE(lamp.value(u"name"_s).toString(), u"lamp"_s);
        QCOMPARE(lamp.value(u"branch"_s).toString(), u"main"_s);
        QCOMPARE(lamp.value(u"changes"_s).toInt(), 1);
        QCOMPARE(lamp.value(u"ahead"_s).toInt(), 1);
        QCOMPARE(lamp.value(u"subject"_s).toString(), u"Brighter"_s);
        QVERIFY(!QFile::exists(trap));

        QSignalSpy done(projects, &Projects::done);
        QSignalSpy failed(projects, &Projects::failed);
        projects->sync(path, u"push"_s);
        QCOMPARE(projects->busy(), path);
        QTRY_COMPARE(done.size(), 1);
        QTRY_COMPARE(projects->list().first().toMap().value(u"ahead"_s).toInt(), 0);

        projects->make(u"synth"_s);
        QTRY_COMPARE(done.size(), 2);
        QTRY_COMPARE(projects->list().size(), 2);
        QVERIFY(QFile::exists(code + u"/synth/.git"_s));
        projects->make(u"synth"_s);
        projects->make(u"../outside"_s);
        projects->clone(u"file:///etc"_s);
        QCOMPARE(failed.size(), 3);
        QVERIFY(git({u"-C"_s, code + u"/synth"_s, u"config"_s, u"remote.origin.url"_s, u"/does/not/exist"_s}));
        projects->sync(code + u"/synth"_s, u"fetch"_s);
        QTRY_COMPARE(failed.size(), 4);
        QVERIFY(!failed.last().at(1).toString().isEmpty());
    }
};

QTEST_GUILESS_MAIN(CodeTest)
#include "code_test.moc"
