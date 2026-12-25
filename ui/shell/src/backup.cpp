#include "backup.h"

#include "projects.h"
#include "session.h"

#include <QCoreApplication>
#include <QDir>
#include <QDirIterator>
#include <QElapsedTimer>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QProcess>
#include <QQmlEngine>
#include <QRegularExpression>
#include <QSet>
#include <QStandardPaths>
#include <QStorageInfo>
#include <QTemporaryDir>
#include <algorithm>
#include <cstdio>

using namespace Qt::StringLiterals;

namespace {

constexpr auto label = "pi-deck-backup.json"_L1;
constexpr int kept = 10;
/// One record of tar.
constexpr qint64 record = 10240;

/// Where emulators keep saved games and their settings, below home.
const QStringList &savePlaces()
{
    static const QStringList places = [] {
        QStringList all;
        for (const auto &config : {u".config/"_s, u".var/app/org.ppsspp.PPSSPP/config/"_s}) {
            all << config + u"ppsspp/PSP/SAVEDATA"_s << config + u"ppsspp/PSP/PPSSPP_STATE"_s << config + u"ppsspp/PSP/SYSTEM"_s;
        }
        for (const auto &config : {u".config/"_s, u".var/app/org.libretro.RetroArch/config/"_s}) {
            all << config + u"retroarch/saves"_s << config + u"retroarch/states"_s << config + u"retroarch/retroarch.cfg"_s
                << config + u"retroarch/config"_s;
        }
        all << u".config/mgba"_s << u".config/melonDS"_s << u".var/app/net.kuribo64.melonDS/config/melonDS"_s
            << u".local/share/dolphin-emu/GC"_s << u".local/share/dolphin-emu/Wii/title"_s
            << u".local/share/dolphin-emu/StateSaves"_s << u".config/dolphin-emu"_s << u".local/share/scummvm"_s
            << u".config/scummvm"_s;
        return all;
    }();
    return places;
}

/// Saved games that lie next to the game.
bool isSave(const QString &name)
{
    static const QSet<QString> endings{u"sav"_s, u"srm"_s, u"dsv"_s, u"sgm"_s, u"eep"_s, u"mcr"_s, u"mcd"_s, u"state"_s};
    const auto ending = QFileInfo(name).suffix().toLower();
    return endings.contains(ending) || (ending.startsWith("state"_L1) && ending.size() <= 7);
}

QString relative(const QString &home, const QString &path)
{
    return path.startsWith(home + u'/') ? path.sliced(home.size() + 1) : QString();
}

/// Can be built again, and is often bigger than everything else.
const QStringList leftOut{u"node_modules"_s, u"__pycache__"_s, u"target"_s, u".venv"_s, u"venv"_s, u".pio"_s, u".esphome"_s};

qint64 sizeOf(const QString &path, bool project)
{
    const QFileInfo info(path);
    if (!info.isDir() || info.isSymLink()) {
        return info.size();
    }
    qint64 size = 0;
    QStringList folders{path};
    while (!folders.isEmpty()) {
        const auto entries = QDir(folders.takeLast()).entryInfoList(QDir::AllEntries | QDir::Hidden | QDir::System | QDir::NoDotAndDotDot);
        for (const auto &entry : entries) {
            if (entry.isDir() && !entry.isSymLink()) {
                if (!project || !leftOut.contains(entry.fileName())) {
                    folders << entry.filePath();
                }
            } else if (!entry.isSymLink()) {
                // Every file costs at least a header.
                size += entry.size() + 1024;
            }
        }
    }
    return size;
}

/// Also for links that lead nowhere, which Qt would refuse.
bool moveOver(const QString &from, const QString &to)
{
    return ::rename(QFile::encodeName(from).constData(), QFile::encodeName(to).constData()) == 0 || QFile::rename(from, to);
}

struct Result
{
    bool good = false;
    QString error;
};

/// Runs tar and looks at how far it is.
Result tar(const QStringList &arguments, const QByteArray &input, const std::function<bool(qint64)> &tell)
{
    QProcess process;
    auto environment = QProcessEnvironment::systemEnvironment();
    environment.insert(u"LC_ALL"_s, u"C.UTF-8"_s);
    // The settings of others in there have no say.
    environment.remove(u"TAR_OPTIONS"_s);
    process.setProcessEnvironment(environment);
    process.setStandardOutputFile(QProcess::nullDevice());
    process.start(u"tar"_s, arguments);
    if (!process.waitForStarted()) {
        return {false, u"tar"_s};
    }
    process.write(input);
    process.closeWriteChannel();
    QByteArray rest;
    QString error;
    const auto listen = [&] {
        rest += process.readAllStandardError();
        qsizetype end = 0;
        while ((end = rest.indexOf('\n')) >= 0) {
            const auto line = QString::fromUtf8(rest.first(end));
            rest.remove(0, end + 1);
            if (line.startsWith("tar: at "_L1)) {
                if (!tell(line.sliced(8).toLongLong() * record)) {
                    return false;
                }
            } else if (error.isEmpty() && line.startsWith("tar: "_L1) && !line.contains("file changed as we read it"_L1)
                       && !line.contains("socket ignored"_L1)) {
                error = line.sliced(5);
            }
        }
        return true;
    };
    while (process.state() != QProcess::NotRunning) {
        process.waitForReadyRead(300);
        if (!listen() || !tell(-1)) {
            process.terminate();
            if (!process.waitForFinished(3000)) {
                process.kill();
                process.waitForFinished();
            }
            return {false, u"stopped"_s};
        }
        process.waitForFinished(1);
    }
    listen();
    // 1 means that something changed while it was read, the rest is there.
    const bool good = process.exitStatus() == QProcess::NormalExit && process.exitCode() <= 1;
    return {good, good ? QString() : error.isEmpty() ? u"tar"_s : error};
}

QStringList checkpoints()
{
    return {u"--checkpoint=200"_s, u"--checkpoint-action=echo=at %u"_s};
}

} // namespace

Backup *Backup::create(QQmlEngine *, QJSEngine *)
{
    static auto *backup = new Backup(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(backup, QJSEngine::CppOwnership);
    return backup;
}

Backup::Backup(QObject *parent)
    : QObject(parent)
{
    m_worker.setMaxThreadCount(1);
    if (Session::isSimulated()) {
        const auto one = [](qint64 time, qint64 size) {
            return QVariantMap{{u"path"_s, QString::number(time)}, {u"time"_s, double(time)}, {u"size"_s, double(size)},
                               {u"parts"_s, QStringList{u"games"_s, u"projects"_s, u"documents"_s}}};
        };
        m_target = u"/media/pideck/nas/Pi-Deck"_s;
        m_reachable = u"yes"_s;
        m_list = {one(1'766'534'400'000, 412'000'000), one(1'766'448'000'000, 409'000'000)};
        return;
    }
    // Looks now and then whether a day is over.
    m_clock.setInterval(20 * 60 * 1000);
    connect(&m_clock, &QTimer::timeout, this, &Backup::look);
    m_clock.start();
}

Backup::~Backup()
{
    m_stopped = true;
    m_worker.clear();
    m_worker.waitForDone();
}

void Backup::setTarget(const QString &target)
{
    if (target != m_target && !Session::isSimulated()) {
        m_target = target;
        m_list.clear();
        m_reachable.clear();
        Q_EMIT settingsChanged();
        Q_EMIT listChanged();
        refresh();
    }
}

void Backup::setParts(const QStringList &parts)
{
    if (parts != m_parts) {
        m_parts = parts;
        Q_EMIT settingsChanged();
    }
}

void Backup::setDaily(bool daily)
{
    if (daily != m_daily) {
        m_daily = daily;
        Q_EMIT settingsChanged();
        if (daily) {
            // Not right away, the user may still be choosing.
            QTimer::singleShot(60'000, this, &Backup::look);
        }
    }
}

QVariantMap Backup::collect(const QString &home, const QStringList &parts, const QStringList &gameFolders, const QStringList &projectFolders)
{
    QVariantMap all;
    const auto add = [&](const QString &part, const QStringList &paths) {
        QStringList found;
        for (const auto &path : paths) {
            const QFileInfo info(home + u'/' + path);
            if (!path.isEmpty() && info.exists()) {
                found << path;
            }
        }
        if (!found.isEmpty()) {
            all.insert(part, found);
        }
    };
    if (parts.contains("games"_L1)) {
        auto paths = savePlaces();
        for (const auto &folder : gameFolders) {
            QDirIterator it(folder, QDir::Files, QDirIterator::Subdirectories);
            for (int n = 0; it.hasNext() && n < 200'000; ++n) {
                it.next();
                if (isSave(it.fileName())) {
                    paths << relative(home, it.filePath());
                }
            }
        }
        add(u"games"_s, paths);
    }
    add(u"deck"_s, {u".config/pideck"_s, u".local/share/pideck/games.json"_s});
    if (parts.contains("projects"_L1)) {
        QStringList paths;
        const auto projects = Projects::find(projectFolders);
        for (const auto &path : projects) {
            paths << relative(home, path);
        }
        add(u"projects"_s, paths);
    }
    const auto standard = [&home](QStandardPaths::StandardLocation location) {
        const auto path = relative(home, QStandardPaths::writableLocation(location));
        // Without folders of its own everything is the home directory.
        return path;
    };
    if (parts.contains("documents"_L1)) {
        add(u"documents"_s, {standard(QStandardPaths::DocumentsLocation)});
    }
    if (parts.contains("pictures"_L1)) {
        add(u"pictures"_s, {standard(QStandardPaths::PicturesLocation)});
    }
    return all;
}

QString Backup::write(const QString &home, const QString &target, const QVariantMap &parts, const QDateTime &time, const Tell &tell,
                      const QStringList &apps)
{
    if (!QDir().mkpath(target)) {
        return u"target"_s;
    }
    qint64 total = 0;
    QStringList paths;
    QStringList left;
    for (auto one = parts.cbegin(); one != parts.cend(); ++one) {
        const bool project = one.key() == "projects"_L1;
        const auto some = one.value().toStringList();
        for (const auto &path : some) {
            if (paths.contains(path)) {
                continue;
            }
            paths << path;
            total += sizeOf(home + u'/' + path, project);
            if (project) {
                static const QRegularExpression special(u"([\\\\*?\\[\\]])"_s);
                auto plain = path;
                plain.replace(special, u"\\\\1"_s);
                for (const auto &out : leftOut) {
                    left << plain + u'/' + out << plain + u"/*/"_s + out;
                }
            }
        }
    }
    if (paths.isEmpty()) {
        return u"nothing"_s;
    }
    // Games compress badly, so the archive can become as big as the files.
    if (QStorageInfo(target).bytesAvailable() < total + (100LL << 20)) {
        return u"space"_s;
    }

    const QTemporaryDir own;
    QFile sheet(own.path() + u'/' + label);
    if (!own.isValid() || !sheet.open(QIODevice::WriteOnly)) {
        return u"target"_s;
    }
    QProcess installed;
    installed.start(u"apt-mark"_s, {u"showmanual"_s});
    installed.waitForFinished(10'000);
    const auto packages = QString::fromUtf8(installed.readAllStandardOutput()).split(u'\n', Qt::SkipEmptyParts);
    sheet.write(QJsonDocument(QJsonObject{{u"version"_s, 1},
                                          {u"time"_s, time.toMSecsSinceEpoch()},
                                          {u"files"_s, total},
                                          {u"parts"_s, QJsonObject::fromVariantMap(parts)},
                                          {u"apps"_s, QJsonArray::fromStringList(apps)},
                                          {u"packages"_s, QJsonArray::fromStringList(packages)}})
                    .toJson());
    sheet.close();
    QFile without(own.path() + u"/left-out"_s);
    if (!without.open(QIODevice::WriteOnly)) {
        return u"target"_s;
    }
    without.write(left.join(u'\n').toUtf8());
    without.close();

    const bool modern = !QStandardPaths::findExecutable(u"zstd"_s).isEmpty();
    const auto name = u"pi-deck-"_s + time.toString(u"yyyy-MM-dd-HHmm"_s) + (modern ? u".tar.zst"_s : u".tar.gz"_s);
    const auto part = target + u"/."_s + name + u".part"_s;
    QStringList arguments{u"--create"_s, modern ? u"--zstd"_s : u"--gzip"_s, u"--file"_s, part};
    arguments += checkpoints();
    arguments << u"--anchored"_s << u"--wildcards"_s << u"--wildcards-match-slash"_s << u"--exclude-from"_s << without.fileName();
    // The sheet comes first, so that looking at a backup is quick.
    arguments << u"--directory"_s << own.path() << QString(label) << u"--directory"_s << home << u"--null"_s << u"--verbatim-files-from"_s
              << u"--files-from=-"_s;
    auto result = tar(arguments, paths.join(QChar(0)).toUtf8(), [&, last = qint64(0)](qint64 at) mutable {
        last = at >= 0 ? at : last;
        return tell(u"save"_s, total > 0 ? qMin(1.0, double(last) / double(total)) : 0);
    });
    if (result.good) {
        // An archive nobody can read is none.
        result = tar(QStringList{u"--list"_s, u"--file"_s, part} + checkpoints(), {}, [&, last = qint64(0)](qint64 at) mutable {
            last = at >= 0 ? at : last;
            return tell(u"check"_s, total > 0 ? qMin(1.0, double(last) / double(total)) : 0);
        });
    }
    if (!result.good) {
        QFile::remove(part);
        return result.error;
    }
    QFile::remove(target + u'/' + name);
    if (!QFile::rename(part, target + u'/' + name)) {
        QFile::remove(part);
        return u"target"_s;
    }
    return {};
}

QVariantList Backup::read(const QString &target)
{
    QVariantList list;
    const auto files = QDir(target).entryInfoList({u"pi-deck-*.tar.zst"_s, u"pi-deck-*.tar.gz"_s}, QDir::Files, QDir::Name | QDir::Reversed);
    for (const auto &file : files) {
        QProcess process;
        process.start(u"tar"_s, {u"--extract"_s, u"--to-stdout"_s, u"--occurrence=1"_s, u"--file"_s, file.filePath(), QString(label)});
        process.waitForFinished(20'000);
        const auto sheet = QJsonDocument::fromJson(process.readAllStandardOutput()).object();
        if (sheet["version"_L1].toInt() != 1) {
            continue;
        }
        const auto known = sheet[sheet.contains("apps"_L1) ? "apps"_L1 : "packages"_L1].toArray().toVariantList();
        QStringList apps;
        for (const auto &one : known) {
            apps << one.toString();
        }
        list << QVariantMap{{u"path"_s, file.filePath()},
                            {u"apps"_s, apps},
                            {u"time"_s, sheet["time"_L1].toDouble()},
                            {u"size"_s, double(file.size())},
                            {u"parts"_s, sheet["parts"_L1].toObject().keys()}};
    }
    std::ranges::stable_sort(list, [](const QVariant &a, const QVariant &b) {
        return a.toMap().value(u"time"_s).toDouble() > b.toMap().value(u"time"_s).toDouble();
    });
    return list;
}

QStringList Backup::spare(const QVariantList &list)
{
    QStringList gone;
    QSet<QString> months;
    // From the oldest on, so that the first one of a month is what stays.
    for (qsizetype i = list.size() - 1; i >= 0; --i) {
        const auto one = list[i].toMap();
        const auto month = QDateTime::fromMSecsSinceEpoch(qint64(one.value(u"time"_s).toDouble())).toString(u"yyyy-MM"_s);
        const bool first = !months.contains(month);
        months.insert(month);
        if (i >= kept && !first) {
            gone << one.value(u"path"_s).toString();
        }
    }
    return gone;
}

QString Backup::bringBack(const QString &path, const QString &home, const QStringList &parts, const QString &before, const Tell &tell)
{
    // Next to where the files belong, so that moving them costs nothing.
    QDir().mkpath(home + u"/.local/share/pideck"_s);
    QTemporaryDir stage(home + u"/.local/share/pideck/restore-XXXXXX"_s);
    if (!stage.isValid()) {
        return u"space"_s;
    }
    const auto size = double(QFileInfo(path).size());
    const auto result = tar(QStringList{u"--extract"_s, u"--no-same-owner"_s, u"--file"_s, path, u"--directory"_s, stage.path()} + checkpoints(), {},
                            [&, last = 0.0](qint64 at) mutable {
                                // Only a guess, the files are bigger than the archive.
                                last = at >= 0 ? qMin(0.95, double(at) / (size * 1.6 + 1)) : last;
                                return tell(u"restore"_s, last);
                            });
    if (!result.good) {
        return result.error;
    }
    QFile file(stage.path() + u'/' + label);
    if (!file.open(QIODevice::ReadOnly)) {
        return u"broken"_s;
    }
    const auto sheet = QJsonDocument::fromJson(file.readAll()).object()["parts"_L1].toObject().toVariantMap();
    QStringList wanted;
    for (const auto &part : parts) {
        wanted += sheet.value(part).toStringList();
    }
    for (const auto &top : std::as_const(wanted)) {
        // The sheet lies on a disk others can write to.
        if (top.isEmpty() || top.startsWith(u'/') || top.split(u'/').contains(".."_L1)) {
            return u"broken"_s;
        }
        const auto root = stage.path() + u'/' + top;
        QStringList files;
        if (const QFileInfo info(root); info.isDir() && !info.isSymLink()) {
            QDirIterator it(root, QDir::AllEntries | QDir::Hidden | QDir::System | QDir::NoDotAndDotDot, QDirIterator::Subdirectories);
            QDir().mkpath(home + u'/' + top);
            while (it.hasNext()) {
                it.next();
                if (it.fileInfo().isSymLink() || !it.fileInfo().isDir()) {
                    files << it.filePath();
                } else {
                    // Empty ones count as well.
                    QDir().mkpath(home + it.filePath().sliced(stage.path().size()));
                }
            }
        } else if (info.exists() || info.isSymLink()) {
            files << root;
        }
        for (int n = 0; const auto &from : std::as_const(files)) {
            if (++n % 50 == 0 && !tell(u"restore"_s, 1)) {
                return u"stopped"_s;
            }
            const auto name = from.sliced(stage.path().size());
            const auto to = home + name;
            QDir().mkpath(QFileInfo(to).path());
            if (const QFileInfo old(to); old.exists() || old.isSymLink()) {
                const QFileInfo fresh(from);
                if (!old.isSymLink() && old.size() == fresh.size() && old.lastModified().toSecsSinceEpoch() == fresh.lastModified().toSecsSinceEpoch()) {
                    continue;
                }
                QDir().mkpath(QFileInfo(before + name).path());
                if (!moveOver(to, before + name)) {
                    return to;
                }
            }
            if (!moveOver(from, to)) {
                return to;
            }
        }
    }
    return {};
}

void Backup::show(const QString &state, qreal progress)
{
    if (state != m_state || qAbs(progress - m_progress) > 0.004) {
        m_state = state;
        m_progress = progress;
        Q_EMIT stateChanged();
    }
}

void Backup::refresh()
{
    if (Session::isSimulated() || m_target.isEmpty()) {
        return;
    }
    m_worker.start([this, target = m_target] {
        // Only looks, a NAS that is asleep takes its time here.
        const QFileInfo folder(target);
        const QFileInfo above(folder.path());
        QString reachable = folder.isDir() || (above.isDir() && above.isWritable()) ? u"yes"_s : u"no"_s;
        if (reachable == "yes"_L1 && QStorageInfo(folder.isDir() ? target : folder.path()).device() == QStorageInfo(QDir::homePath()).device()) {
            reachable = u"same"_s;
        }
        const auto list = read(target);
        QMetaObject::invokeMethod(this, [this, target, reachable, list] {
            if (target == m_target) {
                m_reachable = reachable;
                m_list = list;
                Q_EMIT listChanged();
            }
        });
    });
}

void Backup::save()
{
    begin(false);
}

void Backup::look()
{
    constexpr qint64 day = 24LL * 3600 * 1000;
    const auto now = QDateTime::currentDateTime();
    if (!m_daily || m_held || !m_state.isEmpty() || m_target.isEmpty() || (m_tried.isValid() && m_tried.msecsTo(now) < day / 8)) {
        return;
    }
    const auto last = m_list.isEmpty() ? 0 : qint64(m_list.first().toMap().value(u"time"_s).toDouble());
    if (now.toMSecsSinceEpoch() - last > day) {
        m_tried = now;
        begin(true);
    }
}

void Backup::begin(bool quietly)
{
    if (Session::isSimulated()) {
        Q_EMIT finished(u"save"_s, {}, false);
        return;
    }
    if (!m_state.isEmpty() || m_target.isEmpty()) {
        return;
    }
    m_stopped = false;
    show(u"save"_s, 0);
    m_worker.start([this, quietly, target = m_target, parts = m_parts, games = m_gameFolders, projects = m_projectFolders, apps = m_apps] {
        const auto home = QDir::homePath();
        const auto tell = [this](const QString &state, qreal progress) {
            QMetaObject::invokeMethod(this, [this, state, progress] {
                if (!m_state.isEmpty()) {
                    show(state, progress);
                }
            });
            return !m_stopped;
        };
        // It may have been made in the meantime, for example before a restart.
        const auto known = read(target);
        const auto now = QDateTime::currentDateTime();
        const bool fresh = quietly && !known.isEmpty()
            && now.toMSecsSinceEpoch() - qint64(known.first().toMap().value(u"time"_s).toDouble()) < 24LL * 3600 * 1000;
        const auto error = fresh ? QString() : write(home, target, collect(home, parts, games, projects), now, tell, apps);
        auto list = read(target);
        if (error.isEmpty()) {
            const auto old = spare(list);
            for (const auto &path : old) {
                QFile::remove(path);
            }
            list.removeIf([&old](const QVariant &one) { return old.contains(one.toMap().value(u"path"_s).toString()); });
        }
        QMetaObject::invokeMethod(this, [this, error, list, quietly, fresh] {
            show({}, 0);
            m_list = list;
            Q_EMIT listChanged();
            if (!error.isEmpty()) {
                Q_EMIT failed(error, quietly);
            } else if (!fresh) {
                Q_EMIT finished(u"save"_s, {}, quietly);
            }
        });
    });
}

void Backup::stop()
{
    m_stopped = true;
}

void Backup::restore(const QString &path, const QStringList &parts)
{
    if (Session::isSimulated()) {
        Q_EMIT finished(u"restore"_s, {}, false);
        return;
    }
    if (!m_state.isEmpty()) {
        return;
    }
    m_stopped = false;
    m_oldApps.clear();
    for (const auto &one : std::as_const(m_list)) {
        if (const auto backup = one.toMap(); backup.value(u"path"_s) == path) {
            m_oldApps = backup.value(u"apps"_s).toStringList();
        }
    }
    show(u"restore"_s, 0);
    m_worker.start([this, path, parts] {
        const auto home = QDir::homePath();
        const auto before = home + u"/.local/share/pideck/before-"_s + QDateTime::currentDateTime().toString(u"yyyy-MM-dd-HHmm"_s);
        const auto error = bringBack(path, home, parts, before, [this](const QString &state, qreal progress) {
            QMetaObject::invokeMethod(this, [this, state, progress] {
                if (!m_state.isEmpty()) {
                    show(state, progress);
                }
            });
            return !m_stopped;
        });
        QMetaObject::invokeMethod(this, [this, error, before] {
            show({}, 0);
            if (error.isEmpty()) {
                Q_EMIT finished(u"restore"_s, QFileInfo::exists(before) ? before : QString(), false);
            } else {
                Q_EMIT failed(error, false);
            }
        });
    });
}
