#include "fileops.h"

#include <QCryptographicHash>
#include <QDateTime>
#include <QDir>
#include <QDirIterator>
#include <QFile>
#include <QFileInfo>
#include <QStandardPaths>
#include <QStorageInfo>
#include <QUrl>
#include <cerrno>
#include <cstdio>
#include <fcntl.h>
#include <memory>
#include <sys/stat.h>
#include <sys/vfs.h>
#include <unistd.h>

using namespace Qt::StringLiterals;

namespace {

constexpr qsizetype block = 1 << 20;
const auto partEnding = u".pideck-part"_s;

QByteArray native(const QString &path)
{
    return QFile::encodeName(path);
}

QString join(const QString &directory, const QString &name)
{
    return directory.endsWith(u'/') ? directory + name : directory + u'/' + name;
}

struct Closer
{
    int file;
    ~Closer()
    {
        if (file >= 0) {
            ::close(file);
        }
    }
};

fileops::Outcome failure(const QString &file, int code = errno)
{
    return {.error = qt_error_string(code), .file = file, .code = code};
}

/// Reads until the buffer is full or the file is over.
qsizetype readAll(int file, char *data, qsizetype size)
{
    qsizetype got = 0;
    while (got < size) {
        const auto n = ::read(file, data + got, size_t(size - got));
        if (n < 0 && errno == EINTR) {
            continue;
        }
        if (n < 0) {
            return -1;
        }
        if (n == 0) {
            break;
        }
        got += n;
    }
    return got;
}

bool writeAll(int file, const char *data, qsizetype size)
{
    while (size > 0) {
        const auto n = ::write(file, data, size_t(size));
        if (n < 0 && errno == EINTR) {
            continue;
        }
        if (n < 0) {
            return false;
        }
        data += n;
        size -= n;
    }
    return true;
}

/// Where an earlier attempt can go on. Its end has to be the same as in the
/// source, everything before was written before that.
qint64 goOn(int source, int target, qint64 size)
{
    struct stat info = {};
    if (::fstat(target, &info) != 0 || info.st_size <= 0 || info.st_size > size) {
        return 0;
    }
    const qint64 there = info.st_size / block * block;
    if (there == 0) {
        return 0;
    }
    QByteArray one(block, Qt::Uninitialized);
    QByteArray two(block, Qt::Uninitialized);
    ::lseek(source, there - block, SEEK_SET);
    ::lseek(target, there - block, SEEK_SET);
    const bool same = readAll(source, one.data(), block) == block && readAll(target, two.data(), block) == block && one == two;
    return same ? there : 0;
}

/// Whoever wants both gets a free name before, so here it is only about what
/// an earlier attempt has left, or about replacing.
class Worker
{
public:
    Worker(fileops::Clash clash, const fileops::Report &report, fileops::Attempt &attempt)
        : m_clash(clash)
        , m_report(report)
        , m_attempt(attempt)
    {
    }

    /// `name` in `directory`, or something else that is free.
    fileops::Outcome copy(const QString &from, const QString &directory, const QString &name)
    {
        struct stat info = {};
        if (::lstat(native(from).constData(), &info) != 0) {
            return failure(from);
        }
        auto to = m_attempt.targets.value(from, join(directory, name));
        const auto evade = [&] {
            to = join(directory, fileops::freeName(directory, name));
            m_attempt.targets.insert(from, to);
        };
        struct stat there = {};
        const bool taken = ::lstat(native(to).constData(), &there) == 0;
        if (S_ISDIR(info.st_mode)) {
            if (taken && !S_ISDIR(there.st_mode)) {
                evade();
            }
            return copyDirectory(from, to, info);
        }
        if (taken && m_attempt.done.contains(from) && (info.st_mode & S_IFMT) == (there.st_mode & S_IFMT)
            && info.st_size == there.st_size) {
            // Arrived with an earlier attempt.
            return {.stopped = S_ISREG(info.st_mode) && !m_report(2 * qint64(info.st_size))};
        }
        if (taken) {
            if (there.st_dev == info.st_dev && there.st_ino == info.st_ino) {
                // Onto itself.
                return skip(info);
            }
            if (m_clash == fileops::Clash::Skip) {
                return skip(info);
            }
            if (S_ISDIR(there.st_mode)) {
                evade();
            }
        }
        if (S_ISLNK(info.st_mode)) {
            // The way it was written, not where it leads to.
            QByteArray target(info.st_size > 0 ? qsizetype(info.st_size) + 1 : 4096, '\0');
            const auto length = ::readlink(native(from).constData(), target.data(), size_t(target.size()));
            if (length <= 0) {
                return skip(info);
            }
            target.truncate(length);
            ::unlink(native(to).constData());
            if (::symlink(target.constData(), native(to).constData()) != 0) {
                return skip(info);
            }
            m_attempt.done.insert(from);
            return {};
        }
        if (!S_ISREG(info.st_mode)) {
            return skip(info);
        }
        const auto outcome = copyFile(from, to, info);
        if (outcome.ok()) {
            m_attempt.done.insert(from);
        }
        return outcome;
    }

private:
    fileops::Outcome skip(const struct stat &info)
    {
        fileops::Outcome outcome{.skipped = 1};
        if (S_ISREG(info.st_mode)) {
            outcome.stopped = !m_report(2 * qint64(info.st_size));
        }
        return outcome;
    }

    fileops::Outcome copyDirectory(const QString &from, const QString &to, const struct stat &info)
    {
        if (::mkdir(native(to).constData(), 0777) != 0 && errno != EEXIST) {
            return failure(to);
        }
        fileops::Outcome all;
        const auto names = QDir(from).entryList(QDir::AllEntries | QDir::Hidden | QDir::System | QDir::NoDotAndDotDot);
        for (const auto &name : names) {
            if (fileops::isPart(name)) {
                continue;
            }
            const auto one = copy(join(from, name), to, name);
            all.skipped += one.skipped;
            if (!one.ok()) {
                all.error = one.error;
                all.code = one.code;
                all.file = one.file;
                all.stopped = one.stopped;
                break;
            }
        }
        ::chmod(native(to).constData(), info.st_mode & 0777);
        const timespec times[] = {info.st_atim, info.st_mtim};
        ::utimensat(AT_FDCWD, native(to).constData(), times, 0);
        return all;
    }

    fileops::Outcome copyFile(const QString &from, const QString &to, const struct stat &info)
    {
        const Closer source{::open(native(from).constData(), O_RDONLY | O_CLOEXEC)};
        if (source.file < 0) {
            return failure(from);
        }
        const auto name = QFileInfo(to).fileName();
        const auto part = join(QFileInfo(to).path(), u'.' + name.left(200) + partEnding);
        const Closer target{::open(native(part).constData(), O_RDWR | O_CREAT | O_CLOEXEC, 0600)};
        if (target.file < 0) {
            return failure(to);
        }
        const qint64 size = info.st_size;
        const qint64 begin = goOn(source.file, target.file, size);
        if (::ftruncate(target.file, begin) != 0) {
            return failure(to);
        }
        ::lseek(source.file, begin, SEEK_SET);
        ::lseek(target.file, begin, SEEK_SET);
        ::posix_fadvise(source.file, 0, 0, POSIX_FADV_SEQUENTIAL);
        if (begin > 0 && !m_report(2 * begin)) {
            return {.stopped = true};
        }
        if (!m_buffer) {
            m_buffer = std::make_unique<char[]>(size_t(block));
        }
        QCryptographicHash read(QCryptographicHash::Blake2b_256);
        qint64 written = begin;
        while (true) {
            const auto n = readAll(source.file, m_buffer.get(), block);
            if (n < 0) {
                return failure(from);
            }
            if (n == 0) {
                break;
            }
            read.addData(QByteArrayView(m_buffer.get(), n));
            if (!writeAll(target.file, m_buffer.get(), n)) {
                return failure(to);
            }
            written += n;
            if (!m_report(n)) {
                ::unlink(native(part).constData());
                return {.stopped = true};
            }
        }
        if (::fsync(target.file) != 0) {
            return failure(to);
        }
        // Compared with what is really on the disk, not with the memory.
        ::posix_fadvise(target.file, 0, 0, POSIX_FADV_DONTNEED);
        ::lseek(target.file, begin, SEEK_SET);
        QCryptographicHash back(QCryptographicHash::Blake2b_256);
        for (qint64 left = written - begin; left > 0;) {
            const auto n = readAll(target.file, m_buffer.get(), qMin<qint64>(block, left));
            if (n <= 0) {
                return n < 0 ? failure(to) : failure(to, EIO);
            }
            back.addData(QByteArrayView(m_buffer.get(), n));
            left -= n;
            if (!m_report(n)) {
                ::unlink(native(part).constData());
                return {.stopped = true};
            }
        }
        if (read.result() != back.result()) {
            ::unlink(native(part).constData());
            // Nobody has gone away here, so no number.
            return {.error = qt_error_string(EIO), .file = to};
        }
        ::fchmod(target.file, info.st_mode & 0777);
        const timespec times[] = {info.st_atim, info.st_mtim};
        ::futimens(target.file, times);
        if (::rename(native(part).constData(), native(to).constData()) != 0) {
            return failure(to);
        }
        return {};
    }

    fileops::Clash m_clash;
    const fileops::Report &m_report;
    fileops::Attempt &m_attempt;
    std::unique_ptr<char[]> m_buffer;
};

bool isBelow(const QString &directory, const QString &path)
{
    const auto inner = QFileInfo(directory).canonicalFilePath();
    const auto outer = QFileInfo(path).canonicalFilePath();
    return inner == outer || inner.startsWith(outer + u'/');
}

QString infoFile(const QString &trashed)
{
    return fileops::trashDirectory() + u"/info/"_s + QFileInfo(trashed).fileName() + u".trashinfo"_s;
}

} // namespace

fileops::Amount fileops::measure(const QStringList &paths, const std::function<bool()> &stop)
{
    Amount amount;
    for (const auto &path : paths) {
        const QFileInfo info(path);
        if (info.isSymLink() || !info.isDir()) {
            amount.bytes += info.isSymLink() ? 0 : info.size();
            ++amount.files;
            continue;
        }
        QDirIterator it(path, QDir::Files | QDir::Hidden | QDir::System | QDir::NoDotAndDotDot, QDirIterator::Subdirectories);
        while (it.hasNext() && !(stop && stop())) {
            it.next();
            const auto below = it.fileInfo();
            amount.bytes += below.isSymLink() ? 0 : below.size();
            ++amount.files;
        }
    }
    return amount;
}

fileops::Outcome fileops::copy(const QStringList &paths, const QString &directory, Clash clash, const Report &report, Attempt *attempt)
{
    Attempt first;
    auto &notes = attempt ? *attempt : first;
    Worker worker(clash == Clash::Both ? Clash::Skip : clash, report, notes);
    Outcome all;
    for (const auto &path : paths) {
        if (QFileInfo(path).isDir() && !QFileInfo(path).isSymLink() && isBelow(directory, path)) {
            return {.error = qt_error_string(EINVAL), .file = path};
        }
        const auto name = QFileInfo(path).fileName();
        if (clash == Clash::Both && !notes.targets.contains(path)) {
            notes.targets.insert(path, join(directory, freeName(directory, name)));
        }
        const auto one = worker.copy(path, directory, name);
        all.skipped += one.skipped;
        if (!one.ok()) {
            all.error = one.error;
            all.code = one.code;
            all.file = one.file;
            all.stopped = one.stopped;
            return all;
        }
    }
    return all;
}

fileops::Outcome fileops::move(const QStringList &paths, const QString &directory, Clash clash, const Report &report, Attempt *attempt)
{
    Attempt first;
    auto &notes = attempt ? *attempt : first;
    Outcome all;
    for (const auto &path : paths) {
        struct stat info = {};
        if (notes.done.contains(path) && ::lstat(native(path).constData(), &info) != 0) {
            // Moved with an earlier attempt.
            continue;
        }
        const bool begun = notes.targets.contains(path);
        const auto name = QFileInfo(path).fileName();
        auto to = notes.targets.value(path, join(directory, name));
        if (to == path) {
            ++all.skipped;
            continue;
        }
        const bool taken = QFileInfo::exists(to) || QFileInfo(to).isSymLink();
        if (taken && clash == Clash::Skip && !begun) {
            ++all.skipped;
            if (!report(2 * measure({path}).bytes)) {
                all.stopped = true;
                return all;
            }
            continue;
        }
        if (clash == Clash::Both && !begun) {
            to = join(directory, freeName(directory, name));
        }
        // Directories that are already there are merged, renaming cannot do that.
        const bool merge = taken && (begun || (clash == Clash::Replace && QFileInfo(to).isDir()));
        if (!merge) {
            const auto bytes = 2 * measure({path}).bytes;
            if (::rename(native(path).constData(), native(to).constData()) == 0) {
                notes.done.insert(path);
                if (!report(bytes)) {
                    all.stopped = true;
                    return all;
                }
                continue;
            }
            if (errno != EXDEV) {
                return failure(path);
            }
        }
        notes.targets.insert(path, to);
        const auto one = copy({path}, directory, clash, report, &notes);
        all.skipped += one.skipped;
        if (!one.ok()) {
            all.error = one.error;
            all.code = one.code;
            all.file = one.file;
            all.stopped = one.stopped;
            return all;
        }
        // Whatever was not copied must not get lost.
        if (one.skipped == 0) {
            if (const auto gone = remove({path}); !gone.ok()) {
                return gone;
            }
            notes.done.insert(path);
        }
    }
    return all;
}

fileops::Outcome fileops::trash(const QStringList &paths)
{
    for (const auto &path : paths) {
        if (!isRemote(path)) {
            // A link to nothing is not worth keeping, and Qt would refuse it.
            if (const QFileInfo info(path); info.isSymLink() && !info.exists()) {
                if (::unlink(native(path).constData()) != 0) {
                    return failure(path);
                }
                continue;
            }
            QFile file(path);
            if (!file.moveToTrash()) {
                return {.error = file.errorString(), .file = path};
            }
            continue;
        }
        const auto bin = join(QStorageInfo(path).rootPath(), u".papierkorb"_s);
        if (path == bin || path.startsWith(bin + u'/')) {
            if (const auto gone = remove({path}); !gone.ok()) {
                return gone;
            }
            continue;
        }
        QDir().mkpath(bin);
        const auto to = join(bin, freeName(bin, QFileInfo(path).fileName()));
        if (::rename(native(path).constData(), native(to).constData()) != 0) {
            return failure(path);
        }
    }
    return {};
}

fileops::Outcome fileops::remove(const QStringList &paths, const std::function<bool()> &stop)
{
    for (const auto &path : paths) {
        if (stop && stop()) {
            return {.stopped = true};
        }
        const QFileInfo info(path);
        if (info.isDir() && !info.isSymLink()) {
            QStringList below;
            const auto names =
                QDir(path).entryList(QDir::AllEntries | QDir::Hidden | QDir::System | QDir::NoDotAndDotDot);
            for (const auto &name : names) {
                below << join(path, name);
            }
            if (const auto inside = remove(below, stop); !inside.ok()) {
                return inside;
            }
            if (::rmdir(native(path).constData()) != 0) {
                return failure(path);
            }
        } else if (::unlink(native(path).constData()) != 0) {
            return failure(path);
        }
        // The note about where it came from.
        if (info.path() == trashDirectory() + u"/files"_s) {
            QFile::remove(infoFile(path));
        }
    }
    return {};
}

fileops::Outcome fileops::restore(const QStringList &trashed)
{
    for (const auto &path : trashed) {
        auto origin = originOf(path);
        if (origin.isEmpty()) {
            origin = join(QDir::homePath(), QFileInfo(path).fileName());
        }
        const auto directory = QFileInfo(origin).path();
        if (!QDir().mkpath(directory)) {
            return {.error = qt_error_string(EACCES), .file = origin};
        }
        const auto to = join(directory, freeName(directory, QFileInfo(origin).fileName()));
        if (::rename(native(path).constData(), native(to).constData()) != 0) {
            return failure(origin);
        }
        QFile::remove(infoFile(path));
    }
    return {};
}

QStringList fileops::clashes(const QStringList &paths, const QString &directory)
{
    QStringList names;
    for (const auto &path : paths) {
        const auto name = QFileInfo(path).fileName();
        const QFileInfo there(join(directory, name));
        if (there.exists() || there.isSymLink()) {
            names << name;
        }
    }
    return names;
}

QString fileops::freeName(const QString &directory, const QString &name)
{
    const auto taken = [&directory](const QString &wanted) {
        const QFileInfo info(join(directory, wanted));
        return info.exists() || info.isSymLink();
    };
    if (!taken(name)) {
        return name;
    }
    // `.bashrc` has no ending, `a.tar.gz` has two.
    qsizetype dot = name.lastIndexOf(u'.');
    if (name.endsWith(".tar.gz"_L1) || name.endsWith(".tar.xz"_L1) || name.endsWith(".tar.zst"_L1)) {
        dot = name.lastIndexOf(".tar."_L1);
    }
    const auto stem = dot > 0 ? name.first(dot) : name;
    const auto ending = dot > 0 ? name.sliced(dot) : QString();
    for (int n = 2;; ++n) {
        if (const auto wanted = u"%1 (%2)%3"_s.arg(stem, QString::number(n), ending); !taken(wanted)) {
            return wanted;
        }
    }
}

bool fileops::isAway(int code)
{
    switch (code) {
    case EIO:
    case EHOSTDOWN:
    case EHOSTUNREACH:
    case ENETDOWN:
    case ENETUNREACH:
    case ENETRESET:
    case ENOTCONN:
    case ECONNABORTED:
    case ECONNREFUSED:
    case ECONNRESET:
    case ETIMEDOUT:
    case ESTALE:
        return true;
    }
    return false;
}

bool fileops::isRemote(const QString &path)
{
    struct statfs info = {};
    if (::statfs(native(path).constData(), &info) != 0) {
        return false;
    }
    switch (static_cast<unsigned>(info.f_type)) {
    case 0xFF534D42: // cifs
    case 0xFE534D42: // smb2
    case 0x517B: // smb
    case 0x6969: // nfs
        return true;
    default:
        return false;
    }
}

bool fileops::isPart(const QString &name)
{
    return name.startsWith(u'.') && name.endsWith(partEnding);
}

QString fileops::trashDirectory()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + u"/Trash"_s;
}

QString fileops::originOf(const QString &trashed)
{
    QFile file(infoFile(trashed));
    if (!file.open(QIODevice::ReadOnly)) {
        return {};
    }
    const auto lines = file.readAll().split('\n');
    for (const auto &line : lines) {
        if (line.startsWith("Path=")) {
            const auto path = QUrl::fromPercentEncoding(line.sliced(5).trimmed());
            return path.startsWith(u'/') ? path : join(QDir::homePath(), path);
        }
    }
    return {};
}
