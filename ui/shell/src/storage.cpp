#include "storage.h"

#include "session.h"

#include <QCoreApplication>
#include <QDir>
#include <QDirIterator>
#include <QFile>
#include <QQmlEngine>
#include <QStandardPaths>
#include <QStorageInfo>
#include <algorithm>
#include <dirent.h>
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

using namespace Qt::StringLiterals;

namespace {

QString trashDir()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + u"/Trash"_s;
}

QString thumbnailDir()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation) + u"/thumbnails"_s;
}

/// Counts everything below an open directory and closes it.
qint64 count(int directory, dev_t device, const std::atomic_bool *stop)
{
    auto *entries = fdopendir(directory);
    if (!entries) {
        close(directory);
        return 0;
    }
    qint64 sum = 0;
    while (const auto *entry = readdir(entries)) {
        if (stop && *stop) {
            break;
        }
        const QByteArrayView name(entry->d_name);
        struct stat info = {};
        if (name == "." || name == ".." || fstatat(directory, entry->d_name, &info, AT_SYMLINK_NOFOLLOW) != 0) {
            continue;
        }
        sum += qint64(info.st_blocks) * 512;
        // Other disks have a line of their own.
        if (S_ISDIR(info.st_mode) && info.st_dev == device) {
            const int below = openat(directory, entry->d_name, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
            if (below >= 0) {
                sum += count(below, device, stop);
            }
        }
    }
    closedir(entries);
    return sum;
}

} // namespace

qint64 Storage::sizeOf(const QString &path, const std::atomic_bool *stop)
{
    const auto name = QFile::encodeName(path);
    struct stat info = {};
    if (lstat(name.constData(), &info) != 0) {
        return 0;
    }
    const auto own = qint64(info.st_blocks) * 512;
    if (!S_ISDIR(info.st_mode)) {
        return own;
    }
    const int directory = ::open(name.constData(), O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
    return directory < 0 ? own : own + count(directory, info.st_dev, stop);
}

QVariantList Storage::findVolumes()
{
    static const QByteArrayList remote{"cifs", "smb3", "nfs", "nfs4", "fuse.sshfs", "fuse.rclone"};
    QVariantList volumes;
    QByteArrayList seen;
    const auto all = QStorageInfo::mountedVolumes();
    for (const auto &one : all) {
        const bool network = remote.contains(one.fileSystemType());
        const auto root = one.rootPath();
        if (!one.isValid() || !one.isReady() || (!network && !one.device().startsWith("/dev/"))
            || one.device().startsWith("/dev/loop") || seen.contains(one.device()) || root.startsWith("/boot"_L1)
            || one.bytesTotal() <= 0) {
            continue;
        }
        seen << one.device();
        const bool system = root == "/"_L1;
        volumes << QVariantMap{
            {u"name"_s, system ? QString() : !one.name().isEmpty() ? one.name() : root.section(u'/', -1)},
            {u"path"_s, root},
            {u"kind"_s, system ? u"system"_s : network ? u"network"_s : u"disk"_s},
            {u"total"_s, qreal(one.bytesTotal())},
            {u"free"_s, qreal(one.bytesAvailable())},
        };
    }
    return volumes;
}

Storage *Storage::create(QQmlEngine *, QJSEngine *)
{
    static auto *storage = new Storage(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(storage, QJSEngine::CppOwnership);
    return storage;
}

Storage::Storage(QObject *parent)
    : QObject(parent)
{
    m_worker.setMaxThreadCount(1);
}

Storage::~Storage()
{
    m_stop = true;
    m_worker.waitForDone();
}

void Storage::refresh()
{
    if (m_counting) {
        return;
    }
    if (Session::isSimulated()) {
        constexpr qreal giga = 1e9;
        const auto volume = [](const QString &name, const QString &path, const QString &kind, qreal total, qreal free) {
            return QVariantMap{{u"name"_s, name}, {u"path"_s, path}, {u"kind"_s, kind}, {u"total"_s, total}, {u"free"_s, free}};
        };
        m_volumes = {volume({}, u"/"_s, u"system"_s, 256 * giga, 88 * giga),
                     volume(u"STICK"_s, u"/media/stick"_s, u"disk"_s, 32 * giga, 21 * giga)};
        m_largest.clear();
        const QList<std::pair<QString, qreal>> folders{{u"Roms"_s, 48.2}, {u"Projects"_s, 12.7}, {u".cache"_s, 6.1},
                                                       {u"Videos"_s, 4.9}, {u".local"_s, 3.3}, {u"Music"_s, 2.2}};
        for (const auto &[name, size] : folders) {
            m_largest << QVariantMap{{u"name"_s, name}, {u"path"_s, u"/home/deck/"_s + name}, {u"folder"_s, true},
                                     {u"size"_s, size * giga}};
        }
        m_trash = 1'340'000'000;
        m_thumbnails = 86'000'000;
        Q_EMIT changed();
        return;
    }
    m_counting = true;
    Q_EMIT changed();
    m_worker.start([this] {
        const auto volumes = findVolumes();
        QMetaObject::invokeMethod(this, [this, volumes] {
            m_volumes = volumes;
            Q_EMIT changed();
        });
        const auto trash = sizeOf(trashDir(), &m_stop);
        const auto thumbnails = sizeOf(thumbnailDir(), &m_stop);
        QVariantList largest;
        const auto entries = QDir(QDir::homePath()).entryInfoList(QDir::AllEntries | QDir::Hidden | QDir::NoDotAndDotDot);
        for (const auto &entry : entries) {
            if (m_stop) {
                return;
            }
            if (!entry.isSymLink()) {
                largest << QVariantMap{{u"name"_s, entry.fileName()}, {u"path"_s, entry.filePath()},
                                       {u"folder"_s, entry.isDir()}, {u"size"_s, qreal(sizeOf(entry.filePath(), &m_stop))}};
            }
        }
        std::ranges::sort(largest, [](const QVariant &a, const QVariant &b) {
            return a.toMap().value(u"size"_s).toReal() > b.toMap().value(u"size"_s).toReal();
        });
        largest = largest.first(qMin(largest.size(), 14));
        QMetaObject::invokeMethod(this, [this, trash, thumbnails, largest] {
            m_trash = trash;
            m_thumbnails = thumbnails;
            m_largest = largest;
            m_counting = false;
            Q_EMIT changed();
        });
    });
}

void Storage::emptyTrash()
{
    if (Session::isSimulated()) {
        m_trash = 0;
        Q_EMIT changed();
        Q_EMIT emptied();
        return;
    }
    m_worker.start([this] {
        for (const auto &part : {u"/files"_s, u"/info"_s, u"/expunged"_s}) {
            QDir(trashDir() + part).removeRecursively();
        }
        QFile::remove(trashDir() + u"/directorysizes"_s);
        QMetaObject::invokeMethod(this, [this] {
            Q_EMIT emptied();
            refresh();
        });
    });
}

void Storage::dropThumbnails()
{
    if (Session::isSimulated()) {
        m_thumbnails = 0;
        Q_EMIT changed();
        return;
    }
    m_worker.start([this] {
        QDir(thumbnailDir()).removeRecursively();
        QMetaObject::invokeMethod(this, &Storage::refresh);
    });
}
