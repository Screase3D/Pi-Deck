#include "transfers.h"

#include <QCoreApplication>
#include <QDir>
#include <QFileInfo>
#include <QProcess>
#include <QQmlEngine>
#include <QSet>
#include <QStandardPaths>
#include <QStorageInfo>
#include <QThread>
#include <algorithm>
#include <cerrno>
#include <cstdio>

using namespace Qt::StringLiterals;

namespace {

/// Threads for what may have to wait for a NAS, apart from all the others.
QThreadPool &waiting()
{
    static QThreadPool pool;
    pool.setMaxThreadCount(4);
    return pool;
}

} // namespace

Transfers *Transfers::create(QQmlEngine *, QJSEngine *)
{
    static auto *transfers = new Transfers(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(transfers, QJSEngine::CppOwnership);
    return transfers;
}

Transfers::Transfers(QObject *parent)
    : QObject(parent)
{
    m_worker.setMaxThreadCount(1);
    m_tick.setInterval(250);
    connect(&m_tick, &QTimer::timeout, this, [this] {
        measureSpeed();
        Q_EMIT changed();
    });
}

Transfers::~Transfers()
{
    for (const auto &job : std::as_const(m_jobs)) {
        job->stop = true;
    }
    m_worker.waitForDone();
}

QVariantMap Transfers::describe(const Job &job)
{
    const qint64 total = job.total;
    const qint64 done = job.done;
    return {
        {u"id"_s, job.id},
        {u"kind"_s, job.kind},
        {u"count"_s, job.paths.size()},
        {u"name"_s, QFileInfo(job.paths.value(0)).fileName()},
        {u"target"_s, job.target},
        {u"state"_s, job.state},
        {u"progress"_s, total > 0 ? qMin(1.0, double(done) / double(total)) : -1.0},
        // Every byte is worked through twice.
        {u"speed"_s, job.speed / 2},
        {u"rest"_s, job.speed > 0 ? double(total - done) / job.speed : 0},
        {u"error"_s, job.error},
        {u"file"_s, QFileInfo(job.file).fileName()},
    };
}

QVariantList Transfers::jobs() const
{
    QVariantList list;
    for (const auto &job : m_jobs) {
        list << describe(*job);
    }
    return list;
}

QVariantMap Transfers::current() const
{
    for (const auto &job : m_jobs) {
        if (job->state == "running"_L1 || job->state == "away"_L1) {
            return describe(*job);
        }
    }
    return {};
}

std::shared_ptr<Transfers::Job> Transfers::find(int id) const
{
    const auto it = std::ranges::find_if(m_jobs, [id](const auto &job) { return job->id == id; });
    return it == m_jobs.cend() ? nullptr : *it;
}

void Transfers::measureSpeed()
{
    for (const auto &job : std::as_const(m_jobs)) {
        if (job->state != "running"_L1 || !job->since.isValid()) {
            continue;
        }
        const auto ms = job->since.restart();
        const qint64 done = job->done;
        const double now = double(done - job->seen) * 1000 / double(qMax<qint64>(1, ms));
        job->speed = job->speed > 0 ? job->speed * 0.85 + now * 0.15 : now;
        job->seen = done;
    }
}

void Transfers::add(const QString &kind, const QStringList &paths, const QString &target)
{
    if (paths.isEmpty()) {
        return;
    }
    auto job = std::make_shared<Job>();
    job->id = ++m_last;
    job->kind = kind;
    job->paths = paths;
    job->target = target;
    job->state = u"waiting"_s;
    m_jobs << job;
    Q_EMIT changed();
    if (kind != "copy"_L1 && kind != "move"_L1) {
        enqueue(job);
        return;
    }
    waiting().start([this, job] {
        auto names = fileops::clashes(job->paths, job->target);
        // Copied next to itself something gets another name without asking.
        const bool beside = std::ranges::all_of(job->paths, [&job](const QString &path) {
            return QFileInfo(path).path() == QDir::cleanPath(job->target);
        });
        QMetaObject::invokeMethod(this, [this, job, names, beside] {
            if (beside) {
                job->clash = fileops::Clash::Both;
                enqueue(job);
            } else if (names.isEmpty()) {
                enqueue(job);
            } else {
                job->state = u"asking"_s;
                Q_EMIT changed();
                Q_EMIT clashed(job->id, names);
            }
        });
    });
}

void Transfers::copy(const QStringList &paths, const QString &directory)
{
    add(u"copy"_s, paths, directory);
}

void Transfers::move(const QStringList &paths, const QString &directory)
{
    add(u"move"_s, paths, directory);
}

void Transfers::trash(const QStringList &paths)
{
    add(u"trash"_s, paths, {});
}

void Transfers::remove(const QStringList &paths)
{
    add(u"remove"_s, paths, {});
}

void Transfers::restore(const QStringList &trashed)
{
    add(u"restore"_s, trashed, {});
}

void Transfers::unpack(const QString &archive)
{
    add(u"unpack"_s, {archive}, QFileInfo(archive).path());
}

void Transfers::pack(const QStringList &paths)
{
    add(u"pack"_s, paths, QFileInfo(paths.value(0)).path());
}

void Transfers::resolve(int id, const QString &answer)
{
    const auto job = find(id);
    if (!job || job->state != "asking"_L1) {
        return;
    }
    job->clash = answer == "replace"_L1 ? fileops::Clash::Replace
        : answer == "both"_L1           ? fileops::Clash::Both
                                        : fileops::Clash::Skip;
    enqueue(job);
}

void Transfers::stop(int id)
{
    const auto job = find(id);
    if (!job) {
        return;
    }
    job->stop = true;
    if (job->state == "asking"_L1 || job->state == "waiting"_L1) {
        job->state = u"stopped"_s;
        calm();
        Q_EMIT changed();
    }
}

void Transfers::calm()
{
    const auto busy = std::ranges::any_of(
        m_jobs, [](const auto &j) { return j->state == "running"_L1 || j->state == "waiting"_L1 || j->state == "away"_L1; });
    if (!busy) {
        m_tick.stop();
    }
}

void Transfers::retry(int id)
{
    const auto job = find(id);
    if (!job || (job->state != "failed"_L1 && job->state != "stopped"_L1)) {
        return;
    }
    enqueue(job);
}

void Transfers::tidy()
{
    m_jobs.removeIf([](const auto &job) {
        return job->state == "done"_L1 || job->state == "failed"_L1 || job->state == "stopped"_L1;
    });
    Q_EMIT changed();
}

void Transfers::enqueue(const std::shared_ptr<Job> &job)
{
    job->state = u"waiting"_s;
    job->error.clear();
    job->stop = false;
    job->done = 0;
    job->total = 0;
    job->seen = 0;
    job->speed = 0;
    m_tick.start();
    Q_EMIT changed();
    m_worker.start([this, job, turn = ++job->turn] {
        if (job->stop || job->turn != turn) {
            return;
        }
        QMetaObject::invokeMethod(this, [this, job] {
            job->state = u"running"_s;
            job->since.start();
            Q_EMIT changed();
        });
        const auto outcome = workWithPatience(job);
        QSet<QString> directories;
        for (const auto &path : std::as_const(job->paths)) {
            directories << QFileInfo(path).path();
        }
        if (!job->target.isEmpty()) {
            directories << job->target;
        }
        QMetaObject::invokeMethod(this, [this, job, outcome, directories] {
            job->state = outcome.stopped ? u"stopped"_s : outcome.ok() ? u"done"_s : u"failed"_s;
            job->error = outcome.error;
            job->file = outcome.file;
            for (const auto &directory : directories) {
                Q_EMIT touched(directory);
            }
            calm();
            Q_EMIT changed();
            Q_EMIT finished(describe(*job));
        });
    });
}

fileops::Outcome Transfers::workWithPatience(const std::shared_ptr<Job> &job)
{
    constexpr qint64 patience = 15 * 60 * 1000;
    const bool copies = job->kind == "copy"_L1 || job->kind == "move"_L1;
    const bool remote = copies && (fileops::isRemote(job->target) || fileops::isRemote(job->paths.first()));
    auto paths = job->paths;
    auto outcome = work(*job, paths);
    QElapsedTimer away;
    away.start();
    // The farthest it has come. Always failing at the same place has an end.
    qint64 best = job->done;
    while (remote && !outcome.ok() && !outcome.stopped && fileops::isAway(outcome.code) && away.elapsed() < patience) {
        const auto say = [this, job](const QString &state) {
            QMetaObject::invokeMethod(this, [this, job, state] {
                job->state = state;
                job->speed = 0;
                job->seen = 0;
                job->since.start();
                Q_EMIT changed();
            });
        };
        say(u"away"_s);
        for (int i = 0; i < 25 && !job->stop; ++i) {
            QThread::msleep(200);
        }
        if (job->stop) {
            return {.stopped = true};
        }
        // Both have to be there, or the beginning would already go wrong.
        if (!QFileInfo::exists(job->target) || !QFileInfo(QFileInfo(paths.last()).path()).isDir()) {
            continue;
        }
        if (job->kind == "move"_L1) {
            // Some of them may have arrived already.
            paths.removeIf([](const QString &path) { return !QFileInfo::exists(path) && !QFileInfo(path).isSymLink(); });
            if (paths.isEmpty()) {
                return {};
            }
        }
        job->done = 0;
        job->total = 0;
        say(u"running"_s);
        outcome = work(*job, paths);
        if (job->done > best) {
            best = job->done;
            away.start();
        }
    }
    return outcome;
}

fileops::Outcome Transfers::work(Job &job, const QStringList &paths)
{
    const auto stopped = [&job] { return job.stop.load(); };
    if (job.kind == "trash"_L1) {
        return fileops::trash(job.paths);
    }
    if (job.kind == "remove"_L1) {
        return fileops::remove(job.paths, stopped);
    }
    if (job.kind == "restore"_L1) {
        return fileops::restore(job.paths);
    }
    if (job.kind == "unpack"_L1) {
        const auto archive = job.paths.first();
        auto name = QFileInfo(archive).completeBaseName();
        if (name.endsWith(".tar"_L1)) {
            name.chop(4);
        }
        const auto directory = job.target + u'/' + fileops::freeName(job.target, name);
        if (!QDir().mkpath(directory)) {
            return {.error = qt_error_string(EACCES), .file = directory};
        }
        const bool all = !QStandardPaths::findExecutable(u"bsdtar"_s).isEmpty();
        if (!all && archive.endsWith(".zip"_L1, Qt::CaseInsensitive)) {
            return runTool(job, u"unzip"_s, {u"-q"_s, archive, u"-d"_s, directory}, directory);
        }
        return runTool(job, all ? u"bsdtar"_s : u"tar"_s, {u"-xf"_s, archive, u"-C"_s, directory}, directory);
    }
    if (job.kind == "pack"_L1) {
        const auto first = QFileInfo(job.paths.first());
        const auto name = (job.paths.size() == 1 ? first.fileName() : first.dir().dirName()) + u".zip"_s;
        const auto archive = job.target + u'/' + fileops::freeName(job.target, name);
        QStringList names;
        for (const auto &path : std::as_const(job.paths)) {
            // A name that begins with a dash is not an option.
            names << u"./"_s + QFileInfo(path).fileName();
        }
        const bool all = !QStandardPaths::findExecutable(u"bsdtar"_s).isEmpty();
        auto outcome = all ? runTool(job, u"bsdtar"_s, QStringList{u"--format=zip"_s, u"-cf"_s, archive} + names, job.target)
                           : runTool(job, u"zip"_s, QStringList{u"-qr"_s, archive} + names, job.target);
        if (!outcome.ok()) {
            QFile::remove(archive);
        }
        return outcome;
    }

    const auto amount = fileops::measure(paths, stopped);
    const QStorageInfo place(job.target);
    // Within one disk nothing has to be copied to move it.
    const bool copies = job.kind == "copy"_L1 || (!paths.isEmpty() && QStorageInfo(paths.first()).device() != place.device());
    if (place.isValid() && copies && place.bytesAvailable() < amount.bytes) {
        return {.error = tr("There is not enough space."), .file = job.target};
    }
    job.total = 2 * amount.bytes;
    const fileops::Report report = [&job](qint64 bytes) {
        job.done += bytes;
        return !job.stop;
    };
    return job.kind == "move"_L1 ? fileops::move(paths, job.target, job.clash, report, &job.attempt)
                                 : fileops::copy(paths, job.target, job.clash, report, &job.attempt);
}

fileops::Outcome Transfers::runTool(Job &job, const QString &program, const QStringList &arguments,
                                    const QString &directory)
{
    QProcess tool;
    tool.setWorkingDirectory(directory);
    tool.setStandardInputFile(QProcess::nullDevice());
    tool.setStandardOutputFile(QProcess::nullDevice());
    tool.start(program, arguments);
    if (!tool.waitForStarted()) {
        return {.error = tr("%1 is not installed.").arg(program), .file = job.paths.first()};
    }
    while (!tool.waitForFinished(200)) {
        if (job.stop) {
            tool.kill();
            tool.waitForFinished();
            return {.stopped = true};
        }
        if (tool.state() == QProcess::NotRunning) {
            break;
        }
    }
    if (tool.exitStatus() == QProcess::NormalExit && tool.exitCode() == 0) {
        return {};
    }
    const auto lines = QString::fromLocal8Bit(tool.readAllStandardError()).split(u'\n', Qt::SkipEmptyParts);
    return {.error = lines.isEmpty() ? tr("The archive could not be read.") : lines.last(), .file = job.paths.first()};
}

bool Transfers::isArchive(const QString &path)
{
    static const QStringList endings{u".zip"_s, u".7z"_s, u".rar"_s, u".tar"_s, u".tgz"_s, u".tar.gz"_s, u".tar.xz"_s,
                                     u".tar.zst"_s, u".tar.bz2"_s};
    return std::ranges::any_of(endings, [&path](const QString &e) { return path.endsWith(e, Qt::CaseInsensitive); });
}

void Transfers::rename(const QString &path, const QString &name)
{
    waiting().start([this, path, name] {
        const auto directory = QFileInfo(path).path();
        const auto to = directory + u'/' + name;
        QString error;
        if (name.isEmpty() || name.contains(u'/') || name == "."_L1 || name == ".."_L1) {
            error = tr("This name is not possible.");
        } else if (QFileInfo::exists(to) || QFileInfo(to).isSymLink()) {
            error = tr("Something with this name is already there.");
        } else if (::rename(QFile::encodeName(path).constData(), QFile::encodeName(to).constData()) != 0) {
            // Qt would refuse links that lead nowhere.
            error = qt_error_string(errno);
        }
        QMetaObject::invokeMethod(this, [this, path, directory, error] {
            Q_EMIT touched(directory);
            if (!error.isEmpty()) {
                Q_EMIT failed(QFileInfo(path).fileName(), error);
            }
        });
    });
}

void Transfers::makeFolder(const QString &directory, const QString &name)
{
    waiting().start([this, directory, name] {
        QString error;
        if (name.isEmpty() || name.contains(u'/') || name == "."_L1 || name == ".."_L1) {
            error = tr("This name is not possible.");
        } else if (QFileInfo::exists(directory + u'/' + name)) {
            error = tr("Something with this name is already there.");
        } else if (!QDir(directory).mkdir(name)) {
            error = tr("The folder could not be created here.");
        }
        QMetaObject::invokeMethod(this, [this, directory, name, error] {
            Q_EMIT touched(directory);
            if (!error.isEmpty()) {
                Q_EMIT failed(name, error);
            }
        });
    });
}
