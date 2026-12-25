// Saves a home directory, damages it and brings it back.
#include "backup.h"

#include <QDir>
#include <QFile>
#include <QSignalSpy>
#include <QStandardPaths>
#include <QTemporaryDir>
#include <QProcess>
#include <QTest>

using namespace Qt::StringLiterals;

namespace {

void put(const QString &path, const QByteArray &data)
{
    QDir().mkpath(QFileInfo(path).path());
    QFile file(path);
    QVERIFY(file.open(QIODevice::WriteOnly));
    file.write(data);
}

QByteArray text(const QString &path)
{
    QFile file(path);
    return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
}

const auto carryOn = [](const QString &, qreal) { return true; };

} // namespace

class BackupTest : public QObject
{
    Q_OBJECT

    QTemporaryDir m_dir;
    QString m_home;
    QString m_target;
    QVariantMap m_parts;

private Q_SLOTS:
    void initTestCase()
    {
        if (QStandardPaths::findExecutable(u"tar"_s).isEmpty()) {
            QSKIP("needs tar");
        }
        m_home = m_dir.path() + u"/home"_s;
        m_target = m_dir.path() + u"/nas/Pi-Deck"_s;
        QDir().mkpath(m_dir.path() + u"/nas"_s);
        qputenv("HOME", m_home.toUtf8());
        qputenv("XDG_CONFIG_HOME", (m_home + u"/.config"_s).toUtf8());
        put(m_home + u"/.var/app/org.ppsspp.PPSSPP/config/ppsspp/PSP/SAVEDATA/ULES1/DATA.BIN"_s, "level 7");
        put(m_home + u"/Roms/GBA/Karts.gba"_s, "the game itself");
        put(m_home + u"/Roms/GBA/Karts.sav"_s, "three stars");
        put(m_home + u"/.config/pideck/shell.ini"_s, "[General]\n");
        put(m_home + u"/Projects/la[m]p/.git/HEAD"_s, "ref: refs/heads/main");
        put(m_home + u"/Projects/la[m]p/main.c"_s, "int main() {}");
        put(m_home + u"/Projects/la[m]p/target/big.o"_s, QByteArray(100'000, 'x'));
        put(m_home + u"/Projects/la[m]p/web/node_modules/a.js"_s, "x");
        put(m_home + u"/Documents/target/-- plan ä.txt"_s, "plan");
        put(m_home + u"/Secret/keys.txt"_s, "nobody asked for this");
        QDir().mkpath(m_home + u"/Projects/la[m]p/empty/inside"_s);
        QVERIFY(QFile::link(u"nowhere"_s, m_home + u"/Projects/la[m]p/lost"_s));
    }

    void findsWhatBelongsTogether()
    {
        const auto all = QStringList{u"games"_s, u"projects"_s, u"documents"_s};
        m_parts = Backup::collect(m_home, all, {m_home + u"/Roms"_s}, {m_home + u"/Projects"_s});
        const auto games = m_parts.value(u"games"_s).toStringList();
        QVERIFY(games.contains(u"Roms/GBA/Karts.sav"_s) && !games.contains(u"Roms/GBA/Karts.gba"_s));
        QVERIFY(games.contains(u".var/app/org.ppsspp.PPSSPP/config/ppsspp/PSP/SAVEDATA"_s));
        QCOMPARE(m_parts.value(u"projects"_s).toStringList(), QStringList{u"Projects/la[m]p"_s});
        QCOMPARE(m_parts.value(u"documents"_s).toStringList(), QStringList{u"Documents"_s});
        QCOMPARE(m_parts.value(u"deck"_s).toStringList(), QStringList{u".config/pideck"_s});
    }

    void theWayThereAndBack()
    {
        const auto time = QDateTime::currentDateTime();
        QStringList states;
        QCOMPARE(Backup::write(m_home, m_target, m_parts, time,
                               [&states](const QString &state, qreal progress) {
                                   states << state;
                                   return progress >= 0 && progress <= 1;
                               },
                               {u"retroarch"_s, u"wine"_s}),
                 QString());
        QVERIFY(states.contains(u"save"_s) && states.contains(u"check"_s));
        const auto list = Backup::read(m_target);
        QCOMPARE(list.size(), 1);
        const auto one = list.first().toMap();
        QCOMPARE(one.value(u"time"_s).toDouble(), double(time.toMSecsSinceEpoch()));
        QCOMPARE(one.value(u"parts"_s).toStringList(), QStringList({u"deck"_s, u"documents"_s, u"games"_s, u"projects"_s}));
        QCOMPARE(one.value(u"apps"_s).toStringList(), QStringList({u"retroarch"_s, u"wine"_s}));
        // Nothing half finished lies around.
        QCOMPARE(QDir(m_target).entryList(QDir::Files | QDir::Hidden).size(), 1);

        // One was changed, one is lost, one is new.
        put(m_home + u"/Roms/GBA/Karts.sav"_s, "started again by accident");
        QFile::remove(m_home + u"/Projects/la[m]p/main.c"_s);
        QFile::remove(m_home + u"/Projects/la[m]p/lost"_s);
        QDir(m_home + u"/Projects/la[m]p/empty"_s).removeRecursively();
        put(m_home + u"/Projects/la[m]p/new.c"_s, "new");
        QDir(m_home + u"/Documents"_s).removeRecursively();

        const auto before = m_home + u"/before"_s;
        const auto path = one.value(u"path"_s).toString();
        QCOMPARE(Backup::bringBack(path, m_home, {u"games"_s, u"projects"_s}, before, carryOn), QString());
        QCOMPARE(text(m_home + u"/Roms/GBA/Karts.sav"_s), "three stars");
        QCOMPARE(text(before + u"/Roms/GBA/Karts.sav"_s), "started again by accident");
        QCOMPARE(text(m_home + u"/Projects/la[m]p/main.c"_s), "int main() {}");
        QCOMPARE(text(m_home + u"/Projects/la[m]p/new.c"_s), "new");
        QVERIFY(QFileInfo(m_home + u"/Projects/la[m]p/empty/inside"_s).isDir());
        QVERIFY(QFileInfo(m_home + u"/Projects/la[m]p/lost"_s).isSymLink());
        // Untouched files are no reason to keep a second copy.
        QVERIFY(!QFile::exists(before + u"/Projects/la[m]p/.git/HEAD"_s));
        // Only what was asked for.
        QVERIFY(!QFile::exists(m_home + u"/Documents"_s));
        QCOMPARE(Backup::bringBack(path, m_home, {u"documents"_s}, before, carryOn), QString());
        QCOMPARE(text(m_home + u"/Documents/target/-- plan ä.txt"_s), "plan");

        // What can be built again was left out, what nobody chose as well.
        QDir(m_home + u"/Projects/la[m]p/target"_s).removeRecursively();
        QCOMPARE(Backup::bringBack(path, m_home, {u"projects"_s, u"games"_s, u"documents"_s, u"deck"_s}, before, carryOn), QString());
        QVERIFY(!QFile::exists(m_home + u"/Projects/la[m]p/target"_s));
        QVERIFY(QDir(m_home + u"/.local/share/pideck"_s).entryList({u"restore-*"_s}, QDir::Dirs).isEmpty());
    }

    void troubleLeavesNothingBehind()
    {
        const auto other = m_dir.path() + u"/usb"_s;
        const auto time = QDateTime::currentDateTime();
        QCOMPARE(Backup::write(m_home, other, m_parts, time, [](const QString &, qreal) { return false; }), u"stopped"_s);
        QVERIFY(QDir(other).entryList(QDir::Files | QDir::Hidden).isEmpty());
        QCOMPARE(Backup::write(m_home, other, {}, time, carryOn), u"nothing"_s);
        QCOMPARE(Backup::write(m_home, u"/proc/nowhere"_s, m_parts, time, carryOn), u"target"_s);

        put(other + u"/pi-deck-2026-01-01-0000.tar.gz"_s, "not an archive");
        QVERIFY(Backup::read(other).isEmpty());
        QVERIFY(!Backup::bringBack(other + u"/pi-deck-2026-01-01-0000.tar.gz"_s, m_home, {u"games"_s}, m_home + u"/before2"_s, carryOn).isEmpty());
        QCOMPARE(text(m_home + u"/Roms/GBA/Karts.sav"_s), "three stars");

        // One that somebody has changed reaches for files outside of it.
        put(other + u"/pi-deck-backup.json"_s, R"({"version":1,"parts":{"games":["../../../Roms"]}})");
        const auto changed = other + u"/pi-deck-2026-01-02-0000.tar.gz"_s;
        QCOMPARE(QProcess::execute(u"tar"_s, {u"-czf"_s, changed, u"-C"_s, other, u"pi-deck-backup.json"_s}), 0);
        QCOMPARE(Backup::bringBack(changed, m_home, {u"games"_s}, m_home + u"/before3"_s, carryOn), u"broken"_s);
        QCOMPARE(text(m_home + u"/Roms/GBA/Karts.sav"_s), "three stars");
    }

    void oldOnesMakeRoom()
    {
        QVariantList list;
        // One a day over 70 days, the newest first.
        const QDateTime newest(QDate(2026, 12, 24), QTime(12, 0));
        for (int i = 0; i < 70; ++i) {
            list << QVariantMap{{u"path"_s, QString::number(i)}, {u"time"_s, double(newest.addDays(-i).toMSecsSinceEpoch())}};
        }
        const auto gone = Backup::spare(list);
        // Ten newest, and the first ones of October, November and December.
        QCOMPARE(list.size() - gone.size(), 13);
        QVERIFY(!gone.contains(u"0"_s) && !gone.contains(u"9"_s) && gone.contains(u"10"_s));
        QVERIFY(!gone.contains(u"23"_s) && !gone.contains(u"53"_s) && !gone.contains(u"69"_s));
        QVERIFY(Backup::spare(list.first(5)).isEmpty());
    }

    void happensByItself()
    {
        auto *backup = Backup::create(nullptr, nullptr);
        QSignalSpy finished(backup, &Backup::finished);
        QSignalSpy failed(backup, &Backup::failed);
        backup->setProperty("gameFolders", QStringList{m_home + u"/Roms"_s});
        backup->setTarget(m_dir.path() + u"/nas/Second"_s);
        QTRY_COMPARE(backup->reachable(), u"same"_s);
        backup->save();
        QCOMPARE(backup->state(), u"save"_s);
        QTRY_COMPARE(finished.size(), 1);
        QCOMPARE(failed.size(), 0);
        QCOMPARE(backup->list().size(), 1);
        QVERIFY(backup->state().isEmpty());
        backup->setTarget(u"/does/not/exist"_s);
        QTRY_COMPARE(backup->reachable(), u"no"_s);
    }
};

QTEST_GUILESS_MAIN(BackupTest)
#include "backup_test.moc"
