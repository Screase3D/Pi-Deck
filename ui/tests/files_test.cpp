#include "fileops.h"
#include "folder.h"
#include "thumbs.h"

#include <QDir>
#include <QFile>
#include <QImage>
#include <QQmlEngine>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QTest>
#include <sys/stat.h>

using namespace Qt::StringLiterals;
using fileops::Clash;

class FilesTest : public QObject
{
    Q_OBJECT

    std::unique_ptr<QTemporaryDir> m_dir;
    const fileops::Report m_go = [](qint64) { return true; };

    QString at(const QString &name) const { return m_dir->filePath(name); }
    void write(const QString &name, const QByteArray &text) const
    {
        QDir().mkpath(QFileInfo(at(name)).path());
        QFile file(at(name));
        QVERIFY(file.open(QIODevice::WriteOnly));
        file.write(text);
    }
    QByteArray read(const QString &name) const
    {
        QFile file(at(name));
        return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray("missing");
    }
    /// Different in every place, so that mixed up blocks are noticed.
    static QByteArray much(qsizetype size)
    {
        QByteArray data(size, '\0');
        for (qsizetype i = 0; i < size; ++i) {
            data[i] = char((i * 31 + i / 4099) & 0xff);
        }
        return data;
    }

private Q_SLOTS:
    void init()
    {
        m_dir = std::make_unique<QTemporaryDir>();
        qputenv("XDG_DATA_HOME", QFile::encodeName(at(u"data"_s)));
        write(u"from/a.txt"_s, "one");
        write(u"from/sub/b.txt"_s, "two");
        write(u"from/sub/.hidden"_s, "three");
        QVERIFY(QFile::link(u"b.txt"_s, at(u"from/sub/link"_s)));
        QDir().mkpath(at(u"to"_s));
        QDir().mkpath(at(u"data"_s));
    }

    void picturesOfFilesAreSharedAndRenewed()
    {
        qputenv("XDG_CACHE_HOME", QFile::encodeName(at(u"cache"_s)));
        const auto path = at(u"from/a photo #1 50%.jpg"_s);
        QImage photo(2000, 1000, QImage::Format_RGB32);
        photo.fill(Qt::red);
        QVERIFY(photo.save(path));
        const auto small = thumbs::of(path);
        QCOMPARE(small.size(), QSize(256, 128));
        QVERIFY(small.pixelColor(100, 50).red() > 240);
        // The way other programs look for it.
        const QImage kept(thumbs::cached(path));
        QCOMPARE(kept.size(), small.size());
        QCOMPARE(kept.text(u"Thumb::URI"_s), QString::fromLatin1(QUrl::fromLocalFile(path).toEncoded(QUrl::FullyEncoded)));
        QCOMPARE(kept.text(u"Thumb::MTime"_s), QString::number(QFileInfo(path).lastModified().toSecsSinceEpoch()));
        QCOMPARE(QFileInfo(thumbs::cached(path)).permissions() & (QFile::ReadGroup | QFile::ReadOther), QFile::Permissions());

        // A photo that has changed since.
        photo.fill(Qt::blue);
        QVERIFY(photo.save(path));
        QFile file(path);
        QVERIFY(file.open(QIODevice::ReadWrite) && file.setFileTime(QDateTime::currentDateTime().addSecs(-3600), QFile::FileModificationTime));
        file.close();
        QVERIFY(thumbs::of(path).pixelColor(100, 50).blue() > 240);

        // Neither what is none nor what only says so.
        write(u"from/broken.png"_s, "nothing to see");
        QVERIFY(thumbs::of(at(u"from/broken.png"_s)).isNull());
        QVERIFY(thumbs::of(at(u"from/a.txt"_s)).isNull());
        QVERIFY(thumbs::of(at(u"from/gone.png"_s)).isNull());

        // The way the interface asks for it.
        thumbs::Provider provider;
        QQmlEngine engine;
        const QUrl url(u"image://thumb/"_s + QString::fromLatin1(QUrl::toPercentEncoding(path)) + u"?1766700000"_s);
        QVERIFY(QFile::remove(thumbs::cached(path)));
        auto *response = provider.requestImageResponse(url.toString(QUrl::RemoveScheme | QUrl::RemoveAuthority).mid(1), {});
        QSignalSpy finished(response, &QQuickImageResponse::finished);
        QTRY_COMPARE(finished.size(), 1);
        // It has gone through all of the work, for a file with a difficult name.
        QVERIFY(QFile::exists(thumbs::cached(path)));
        delete response;
    }

    void copiesEverything()
    {
        const auto data = much(3'500'000);
        write(u"from/big.iso"_s, data);
        ::chmod(QFile::encodeName(at(u"from/a.txt"_s)).constData(), 0750);
        qint64 done = 0;
        const auto amount = fileops::measure({at(u"from"_s)});
        const auto outcome = fileops::copy({at(u"from"_s)}, at(u"to"_s), Clash::Skip, [&done](qint64 n) {
            done += n;
            return true;
        });
        QVERIFY2(outcome.ok(), qPrintable(outcome.error));
        QCOMPARE(read(u"to/from/big.iso"_s), data);
        QCOMPARE(read(u"to/from/sub/.hidden"_s), "three");
        QCOMPARE(read(u"to/from/sub/link"_s), "two");
        QVERIFY(QFileInfo(at(u"to/from/sub/link"_s)).isSymLink());
        QVERIFY(QFileInfo(at(u"to/from/a.txt"_s)).isExecutable());
        QCOMPARE(QFileInfo(at(u"to/from/a.txt"_s)).lastModified(), QFileInfo(at(u"from/a.txt"_s)).lastModified());
        // Read once and compared once.
        QCOMPARE(done, 2 * amount.bytes);
        QVERIFY(!QDir(at(u"to/from"_s)).entryList(QDir::Hidden | QDir::Files).join(u' ').contains("part"_L1));
    }

    void doesWithTwinsWhatTheUserWants()
    {
        write(u"to/a.txt"_s, "old");
        QCOMPARE(fileops::clashes({at(u"from/a.txt"_s), at(u"from/sub"_s)}, at(u"to"_s)), QStringList{u"a.txt"_s});
        auto outcome = fileops::copy({at(u"from/a.txt"_s)}, at(u"to"_s), Clash::Skip, m_go);
        QVERIFY(outcome.ok() && outcome.skipped == 1);
        QCOMPARE(read(u"to/a.txt"_s), "old");
        QVERIFY(fileops::copy({at(u"from/a.txt"_s)}, at(u"to"_s), Clash::Both, m_go).ok());
        QCOMPARE(read(u"to/a (2).txt"_s), "one");
        QVERIFY(fileops::copy({at(u"from/a.txt"_s)}, at(u"to"_s), Clash::Replace, m_go).ok());
        QCOMPARE(read(u"to/a.txt"_s), "one");
        // Next to itself.
        QVERIFY(fileops::copy({at(u"from/sub"_s)}, at(u"from"_s), Clash::Both, m_go).ok());
        QCOMPARE(read(u"from/sub (2)/b.txt"_s), "two");
        QCOMPARE(fileops::freeName(at(u"to"_s), u"a.txt"_s), u"a (3).txt"_s);
    }

    void goesOnWhereItStopped()
    {
        const auto data = much(5 * 1024 * 1024 + 77);
        write(u"from/big.iso"_s, data);
        // What a broken attempt leaves behind.
        write(u"to/.big.iso.pideck-part"_s, data.first(3 * 1024 * 1024 + 5));
        QList<qint64> steps;
        const auto outcome = fileops::copy({at(u"from/big.iso"_s)}, at(u"to"_s), Clash::Skip, [&steps](qint64 n) {
            steps << n;
            return true;
        });
        QVERIFY2(outcome.ok(), qPrintable(outcome.error));
        QCOMPARE(steps.first(), 2 * 3 * 1024 * 1024);
        QCOMPARE(read(u"to/big.iso"_s), data);
        // Something else with the same name is not a beginning.
        write(u"to/.big.iso.pideck-part"_s, QByteArray(2 * 1024 * 1024, 'x'));
        QVERIFY(fileops::copy({at(u"from/big.iso"_s)}, at(u"to"_s), Clash::Replace, m_go).ok());
        QCOMPARE(read(u"to/big.iso"_s), data);
    }

    void stopsAndCleansUp()
    {
        write(u"from/big.iso"_s, much(3 * 1024 * 1024));
        const auto outcome = fileops::copy({at(u"from/big.iso"_s)}, at(u"to"_s), Clash::Skip, [](qint64) { return false; });
        QVERIFY(outcome.stopped);
        QVERIFY(QDir(at(u"to"_s)).isEmpty(QDir::AllEntries | QDir::Hidden | QDir::NoDotAndDotDot));
    }

    void movesAndMerges()
    {
        write(u"to/from/a.txt"_s, "old");
        write(u"to/from/other.txt"_s, "stays");
        QVERIFY(fileops::move({at(u"from"_s)}, at(u"to"_s), Clash::Replace, m_go).ok());
        QCOMPARE(read(u"to/from/a.txt"_s), "one");
        QCOMPARE(read(u"to/from/other.txt"_s), "stays");
        QCOMPARE(read(u"to/from/sub/b.txt"_s), "two");
        QVERIFY(!QFileInfo::exists(at(u"from"_s)));
        // Never into itself.
        QVERIFY(!fileops::copy({at(u"to"_s)}, at(u"to/from"_s), Clash::Both, m_go).ok());
        QVERIFY(!fileops::move({at(u"to"_s)}, at(u"to/from"_s), Clash::Both, m_go).ok());
        QCOMPARE(read(u"to/from/a.txt"_s), "one");
    }

    void anotherAttemptGoesOn()
    {
        write(u"from/c.txt"_s, "four");
        write(u"to/from/a.txt"_s, "somebody else's");
        // Stops with the second file.
        int left = 3;
        const fileops::Report soon = [&left](qint64) { return --left > 0; };
        fileops::Attempt attempt;
        QVERIFY(fileops::copy({at(u"from"_s)}, at(u"to"_s), Clash::Both, soon, &attempt).stopped);
        const auto other = u"to/from (2)"_s;
        QVERIFY(QFileInfo(at(other)).isDir());
        const auto again = fileops::copy({at(u"from"_s)}, at(u"to"_s), Clash::Both, m_go, &attempt);
        QVERIFY(again.ok());
        QCOMPARE(again.skipped, 0);
        QCOMPARE(read(other + u"/sub/b.txt"_s), "two");
        QCOMPARE(read(other + u"/c.txt"_s), "four");
        QCOMPARE(read(u"to/from/a.txt"_s), "somebody else's");
        QCOMPARE(QDir(at(u"to"_s)).entryList(QDir::Dirs | QDir::NoDotAndDotDot).size(), 2);
        // Whatever has vanished from the target in the meantime comes again.
        QFile::remove(at(other + u"/c.txt"_s));
        QVERIFY(fileops::copy({at(u"from"_s)}, at(u"to"_s), Clash::Both, m_go, &attempt).ok());
        QCOMPARE(read(other + u"/c.txt"_s), "four");
        // Half of it was moved, the names below lead to the same places.
        fileops::Attempt moving;
        moving.targets.insert(at(u"from"_s), at(u"to/from (2)"_s));
        moving.done = attempt.done;
        QVERIFY(fileops::move({at(u"from"_s)}, at(u"to"_s), Clash::Both, m_go, &moving).ok());
        QVERIFY(!QFileInfo::exists(at(u"from"_s)));
        QCOMPARE(read(other + u"/a.txt"_s), "one");
        // Once more has nothing left to do and says so.
        QVERIFY(fileops::move({at(u"from"_s)}, at(u"to"_s), Clash::Both, m_go, &moving).ok());
        QVERIFY(!QFileInfo::exists(at(u"to/from (3)"_s)));
    }

    void linksThatLeadNowhere()
    {
        QVERIFY(QFile::link(u"nothing"_s, at(u"from/lost"_s)));
        QVERIFY(fileops::copy({at(u"from/lost"_s)}, at(u"to"_s), Clash::Skip, m_go).ok());
        QCOMPARE(QFile::symLinkTarget(at(u"to/lost"_s)), at(u"to/nothing"_s));
        QVERIFY(fileops::trash({at(u"from/lost"_s)}).ok());
        QVERIFY(!QFileInfo(at(u"from/lost"_s)).isSymLink());
    }

    void takesThingsOutOfTheTrash()
    {
        const auto path = at(u"from/sub"_s);
        QVERIFY(fileops::trash({path}).ok());
        QVERIFY(!QFileInfo::exists(path));
        const auto trashed = QDir(fileops::trashDirectory() + u"/files"_s).entryInfoList(QDir::Dirs | QDir::NoDotAndDotDot);
        if (trashed.isEmpty()) {
            QSKIP("the trash of this disk is somewhere else");
        }
        QCOMPARE(fileops::originOf(trashed.first().filePath()), path);
        const auto shown = Folder::list(u"trash:/"_s, false);
        QCOMPARE(shown.entries.size(), 1);
        QCOMPARE(shown.entries.first().name, u"sub"_s);
        QVERIFY(fileops::restore({trashed.first().filePath()}).ok());
        QCOMPARE(read(u"from/sub/b.txt"_s), "two");
        QVERIFY(QDir(fileops::trashDirectory() + u"/info"_s).isEmpty());
    }

    void deletesWithoutFollowingLinks()
    {
        write(u"safe/keep.txt"_s, "keep");
        QVERIFY(QFile::link(at(u"safe"_s), at(u"from/sub/away"_s)));
        QVERIFY(fileops::remove({at(u"from"_s)}).ok());
        QVERIFY(!QFileInfo::exists(at(u"from"_s)));
        QCOMPARE(read(u"safe/keep.txt"_s), "keep");
    }

    void listsAndKeepsTheChoice()
    {
        write(u"from/a10.txt"_s, "xxxxxxxxxx");
        write(u"from/a9.txt"_s, "x");
        write(u"from/.dot"_s, "x");
        Folder folder;
        QSignalSpy listed(&folder, &Folder::listed);
        folder.setPath(at(u"from"_s));
        QTRY_VERIFY(!listed.isEmpty());
        const auto names = [&folder] {
            QStringList names;
            for (int i = 0; i < folder.count(); ++i) {
                names << folder.at(i).value(u"name"_s).toString();
            }
            return names;
        };
        QCOMPARE(names(), (QStringList{u"sub"_s, u"a.txt"_s, u"a9.txt"_s, u"a10.txt"_s}));
        folder.toggle(folder.find(u"a10.txt"_s));
        folder.toggle(folder.find(u"a9.txt"_s));
        QCOMPARE(folder.chosenSize(), 11.0);
        // Something new appears, the choice stays with the files.
        write(u"from/a0.txt"_s, "new");
        QTRY_COMPARE(folder.count(), 5);
        QCOMPARE(folder.chosenPaths(), (QStringList{at(u"from/a9.txt"_s), at(u"from/a10.txt"_s)}));
        QVERIFY(QFile::remove(at(u"from/a9.txt"_s)));
        QTRY_COMPARE(folder.chosen(), 1);
        folder.setOrder(u"size"_s);
        QCOMPARE(names().at(1), u"a10.txt"_s);
        folder.setHidden(true);
        QTRY_VERIFY(names().contains(u".dot"_s));
        folder.setPath(at(u"nowhere"_s));
        QTRY_COMPARE(folder.problem(), u"missing"_s);
        QCOMPARE(folder.count(), 0);
    }
};

QTEST_GUILESS_MAIN(FilesTest)
#include "files_test.moc"
