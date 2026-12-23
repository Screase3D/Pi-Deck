#include "processes.h"

#include <QDir>
#include <QFile>
#include <QTemporaryDir>
#include <QTest>

using namespace Qt::StringLiterals;

class ProcessesTest : public QObject
{
    Q_OBJECT

    static void write(const QString &path, const QByteArray &text)
    {
        QDir().mkpath(QFileInfo(path).path());
        QFile file(path);
        QVERIFY(file.open(QIODevice::WriteOnly));
        file.write(text);
    }
    /// Fields 14, 15, 22 and 24 of `stat` are the ones that matter.
    static QByteArray stat(const QByteArray &name, int user, int system, int started, int pages)
    {
        return "1 (" + name + ") S 1 1 1 0 -1 0 0 0 0 0 " + QByteArray::number(user) + ' ' + QByteArray::number(system)
            + " 0 0 20 0 1 0 " + QByteArray::number(started) + " 1000 " + QByteArray::number(pages) + " 0 0\n";
    }

private Q_SLOTS:
    void readsNamesWithBrackets()
    {
        QTemporaryDir dir;
        write(dir.filePath(u"stat"_s), "cpu  100 0 100 800 0 0 0 0 0 0\ncpu0 1 1 1 1\n");
        write(dir.filePath(u"42/stat"_s), stat("odd) (name", 30, 12, 777, 51200));
        const auto reading = Processes::read(dir.path());
        QCOMPARE(reading.total, 1000u);
        QCOMPARE(reading.items.size(), 1);
        const auto item = reading.items.value(42);
        QCOMPARE(item.name, u"odd) (name"_s);
        QCOMPARE(item.ticks, 42u);
        QCOMPARE(item.started, 777u);
        QVERIFY(item.memory >= 200);
        QVERIFY(item.own);
    }

    void ranksByTheTimeInBetween()
    {
        Processes::Reading before{.total = 1000, .items = {}};
        Processes::Reading now{.total = 1400, .items = {}};
        const auto add = [&](int pid, quint64 ticksBefore, quint64 ticksNow, int memory, quint64 started = 1) {
            before.items.insert(pid, {.pid = pid, .started = 1, .ticks = ticksBefore, .name = {}, .memory = memory});
            now.items.insert(pid, {.pid = pid, .started = started, .ticks = ticksNow, .name = {}, .memory = memory});
        };
        add(1, 9000, 9040, 10); // 10 %
        add(2, 0, 100, 20); // 25 %
        add(3, 500, 500, 900); // idle, large
        add(4, 50, 70, 5, 2); // same number, another program
        add(5, 0, 400, 0); // a kernel thread

        auto items = Processes::rank(before, now, false, 3);
        QCOMPARE(items.size(), 3);
        QCOMPARE(items[0].pid, 2);
        QCOMPARE(items[0].cpu, 25.0);
        QCOMPARE(items[1].pid, 1);
        QCOMPARE(items[2].pid, 3);
        items = Processes::rank(before, now, true, 10);
        QCOMPARE(items.size(), 4);
        QCOMPARE(items[0].pid, 3);
        QCOMPARE(items[3].cpu, 0.0);
    }

    void refusesWhatIsNotTheUsers()
    {
        Processes processes;
        QVERIFY(!processes.stop(1, 0));
        QVERIFY(!processes.stop(int(QCoreApplication::applicationPid()), 0));
    }
};

QTEST_GUILESS_MAIN(ProcessesTest)
#include "processes_test.moc"
