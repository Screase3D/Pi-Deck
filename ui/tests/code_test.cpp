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
        QTest::newRow("too deep") << QString(5000, u'(') + u"1+1"_s << QString();
    }
    void sumsAreSolved()
    {
        QFETCH(QString, text);
        QFETCH(QString, result);
        QCOMPARE(Finder::calculate(text), result);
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
