#include "games.h"

#include "covers.h"
#include "discs.h"
#include "session.h"

#include <QCollator>
#include <QCoreApplication>
#include <QCryptographicHash>
#include <QDateTime>
#include <QDir>
#include <QDirIterator>
#include <QFile>
#include <QFileInfo>
#include <QJsonDocument>
#include <QJsonObject>
#include <QProcess>
#include <QQmlEngine>
#include <QRegularExpression>
#include <QSaveFile>
#include <QStandardPaths>
#include <QUrl>
#include <algorithm>
#include <csignal>
#include <sys/syscall.h>
#include <unistd.h>
#include <utility>

using namespace Qt::StringLiterals;

namespace {

/// The kernel tells when a program ends, even if it is not our child.
int openProcess(qint64 pid)
{
    return int(::syscall(SYS_pidfd_open, pid_t(pid), 0));
}

QVariantMap readMap(const QString &name)
{
    QFile file(name);
    return file.open(QIODevice::ReadOnly) ? QJsonDocument::fromJson(file.readAll()).object().toVariantMap() : QVariantMap();
}

void write(const QString &name, const QVariantMap &map)
{
    QDir().mkpath(QFileInfo(name).path());
    QSaveFile file(name);
    if (file.open(QIODevice::WriteOnly)) {
        file.write(QJsonDocument(QJsonObject::fromVariantMap(map)).toJson());
        file.commit();
    }
}

QString besides(const QFileInfo &game)
{
    static const QStringList endings{u".png"_s, u".jpg"_s, u".jpeg"_s, u".webp"_s};
    const auto base = game.completeBaseName();
    for (const auto &directory : {game.path(), game.path() + u"/covers"_s, game.path() + u"/media"_s,
                                  game.path() + u"/images"_s}) {
        for (const auto &ending : endings) {
            if (const auto file = directory + u'/' + base + ending; QFileInfo::exists(file)) {
                return file;
            }
        }
    }
    return {};
}

struct Status
{
    qint64 parent = 0;
    /// When it was started, which tells it from a later one with its number.
    QByteArray begin;
};

Status status(qint64 process)
{
    QFile file(u"/proc/%1/stat"_s.arg(process));
    if (!file.open(QIODevice::ReadOnly)) {
        return {};
    }
    // The name in brackets may contain anything.
    const auto text = file.readAll();
    const auto fields = text.mid(text.lastIndexOf(')') + 2).split(' ');
    return fields.size() > 19 ? Status{fields[1].toLongLong(), fields[19]} : Status{};
}

void release(const QString &notes)
{
    QFile file(notes);
    if (!file.open(QIODevice::ReadOnly)) {
        return;
    }
    const auto lines = file.readAll().split('\n');
    // Those at the end first, so that nobody waits for a child.
    for (auto line = lines.crbegin(); line != lines.crend(); ++line) {
        const auto parts = line->split(' ');
        const auto id = parts.first().toLongLong();
        if (parts.size() == 2 && id > 1 && !parts[1].isEmpty() && status(id).begin == parts[1]) {
            ::kill(pid_t(id), SIGCONT);
        }
    }
    file.remove();
}

} // namespace

Games *Games::create(QQmlEngine *, QJSEngine *)
{
    static auto *games = new Games(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(games, QJSEngine::CppOwnership);
    return games;
}

QString Games::memoryFile()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + u"/pideck/games.json"_s;
}

QString Games::padFile()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + u"/pideck/pads.json"_s;
}

QString Games::pausedFile()
{
    return QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation) + u"/pideck-paused"_s;
}

QList<qint64> Games::family(qint64 process)
{
    QHash<qint64, QList<qint64>> children;
    const auto folders = QDir(u"/proc"_s).entryList(QDir::Dirs | QDir::NoDotAndDotDot);
    for (const auto &folder : folders) {
        bool number = false;
        const auto id = folder.toLongLong(&number);
        if (number) {
            children[status(id).parent] << id;
        }
    }
    QList<qint64> all{process};
    for (qsizetype i = 0; i < all.size(); ++i) {
        all << children.value(all[i]);
    }
    return all;
}

void Games::hold(qint64 process, bool still)
{
    if (!still) {
        release(pausedFile());
        return;
    }
    QByteArray notes;
    const auto all = family(process);
    for (const auto id : all) {
        notes += QByteArray::number(id) + ' ' + status(id).begin + '\n';
    }
    // First the note, then the pause.
    QFile file(pausedFile());
    if (!file.open(QIODevice::WriteOnly) || file.write(notes) != notes.size() || !file.flush()) {
        return;
    }
    for (const auto id : all) {
        ::kill(pid_t(id), SIGSTOP);
    }
}

void Games::setPaused(bool paused)
{
    if (paused == m_paused || (paused && m_running.isEmpty())) {
        return;
    }
    if (paused) {
        count();
        m_minute.stop();
    } else {
        m_time.start();
        m_counted = 0;
        m_minute.start();
    }
    m_paused = paused;
    m_signals.start([process = m_pid, paused] { hold(process, paused); });
    Q_EMIT pausedChanged();
}

void Games::setPad(const QString &key, const QVariantMap &layout)
{
    if (layout.isEmpty()) {
        m_pads.remove(key);
    } else {
        m_pads[key] = layout;
    }
    Q_EMIT padsChanged();
    if (!Session::isSimulated()) {
        m_worker.start([pads = m_pads] { write(padFile(), pads); });
    }
}

Games::Games(QObject *parent)
    : QObject(parent)
{
    m_worker.setMaxThreadCount(1);
    m_signals.setMaxThreadCount(1);
    m_minute.setInterval(60'000);
    connect(&m_minute, &QTimer::timeout, this, [this] {
        // A flat power bank must not cost the whole evening.
        count();
    });
    if (Session::isSimulated()) {
        const auto one = [this](const QString &title, const QString &console, const QString &picture) {
            m_found << Found{u"/home/deck/Roms/%1/%2"_s.arg(console, title), title, console,
                             picture.isEmpty() ? QString() : u"qrc:/images/%1-small.jpg"_s.arg(picture)};
        };
        one(u"Sturmfischer"_s, u"psp"_s, u"sea"_s);
        one(u"Frostkrone"_s, u"psp"_s, u"mountains"_s);
        one(u"Orbit Neun"_s, u"gba"_s, u"space"_s);
        one(u"Bienenstaat"_s, u"snes"_s, QString());
        one(u"Kartkaiser"_s, u"n64"_s, u"desert"_s);
        one(u"Moosgolem"_s, u"snes"_s, u"aurora"_s);
        one(u"Nachtexpress"_s, u"psx"_s, u"city"_s);
        m_memory[m_found.first().path] = QVariantMap{{u"seconds"_s, 6 * 3600}, {u"last"_s, 1'766'000'000'000.0}, {u"favourite"_s, true}};
        show();
        return;
    }
    // Whatever an interface before this one has left standing goes on.
    m_signals.start([] { release(pausedFile()); });
    // The first look needs it anyway, a few kilobytes.
    m_worker.start([this] {
        const auto memory = readMap(memoryFile());
        const auto pads = readMap(padFile());
        QMetaObject::invokeMethod(this, [this, memory, pads] {
            m_memory = memory;
            m_pads = pads;
            Q_EMIT padsChanged();
            refresh();
        });
    });
}

Games::~Games()
{
    setPaused(false);
    m_signals.waitForDone();
    m_worker.waitForDone();
    if (m_process >= 0) {
        ::close(m_process);
    }
}

void Games::setFolders(const QStringList &folders)
{
    if (folders != m_folders) {
        m_folders = folders;
        Q_EMIT foldersChanged();
        refresh();
    }
}

QStringList Games::where() const
{
    if (!m_folders.isEmpty()) {
        return m_folders;
    }
    const auto home = QDir::homePath();
    QStringList usual;
    for (const auto &name : {u"/Roms"_s, u"/roms"_s, u"/ROMs"_s, u"/Games"_s, u"/Spiele"_s, u"/RetroPie/roms"_s}) {
        if (QFileInfo(home + name).isDir()) {
            usual << home + name;
        }
    }
    return usual;
}

QString Games::home() const
{
    const auto places = where();
    return places.isEmpty() ? QDir::homePath() + u"/Roms"_s : places.first();
}

void Games::makeFolders()
{
    if (Session::isSimulated()) {
        return;
    }
    m_worker.start([this, base = home()] {
        for (const auto &name : {u"PSP"_s, u"GBA"_s, u"GB"_s, u"NDS"_s, u"NES"_s, u"SNES"_s, u"N64"_s, u"PSX"_s, u"MegaDrive"_s}) {
            QDir().mkpath(base + u'/' + name);
        }
        QMetaObject::invokeMethod(this, [this] {
            Q_EMIT foldersChanged();
            refresh();
        });
    });
}

QString Games::tidy(const QString &name)
{
    static const QRegularExpression brackets(u"\\s*[\\(\\[][^\\)\\]]*[\\)\\]]"_s);
    auto title = QFileInfo(name).completeBaseName();
    title.remove(brackets);
    title.replace(u'_', u' ');
    title = title.simplified();
    // `Legend, The` the way it is spoken.
    for (const auto &article : {u", The"_s, u", Der"_s, u", Die"_s, u", Das"_s}) {
        if (title.endsWith(article)) {
            title = article.sliced(2) + u' ' + title.chopped(article.size());
        }
    }
    return title.isEmpty() ? QFileInfo(name).completeBaseName() : title;
}

QString Games::coverFolder()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + u"/pideck/covers"_s;
}

void Games::setCover(const QString &path, const QString &file)
{
    for (auto &game : m_found) {
        if (game.path == path) {
            game.cover = file;
            game.stopgap = false;
        }
    }
    show();
}

QList<Games::Found> Games::scan(const QStringList &folders, const QString &covers, const QString &fetched)
{
    QList<Found> games;
    QDir().mkpath(covers);
    for (const auto &folder : folders) {
        const auto root = QFileInfo(folder).fileName();
        QDirIterator it(folder, QDir::Files, QDirIterator::Subdirectories | QDirIterator::FollowSymlinks);
        // Somebody might choose the whole disk.
        for (int n = 0; it.hasNext() && n < 200'000 && games.size() < 5000; ++n) {
            it.next();
            const auto file = it.fileInfo();
            const auto below = file.path().mid(folder.size()).split(u'/', Qt::SkipEmptyParts);
            const auto console = ::consoles::consoleOf(file.fileName(), QStringList{root} + below);
            if (console.isEmpty()) {
                continue;
            }
            // The image belongs to the sheet next to it.
            Found game{file.filePath(), tidy(file.fileName()), console, besides(file)};
            if (game.cover.isEmpty() && !fetched.isEmpty()) {
                if (const auto picture = Covers::place(fetched, game); QFileInfo::exists(picture)) {
                    game.cover = picture;
                }
            }
            // Installed games of a PSP are all called the same.
            if (file.fileName().compare("eboot.pbp"_L1, Qt::CaseInsensitive) == 0) {
                game.title = tidy(file.dir().dirName() + u".x"_s);
            }
            if (console == "psp"_L1) {
                const auto mark = file.filePath() + QString::number(file.lastModified().toMSecsSinceEpoch());
                const auto key = QString::fromLatin1(
                    QCryptographicHash::hash(mark.toUtf8(), QCryptographicHash::Sha1).toHex());
                const auto picture = covers + u'/' + key + u".png"_s;
                const auto scene = covers + u'/' + key + u"-scene.png"_s;
                const auto words = covers + u'/' + key + u".label"_s;
                if (!QFileInfo::exists(words)) {
                    const auto label = discs::read(file.filePath());
                    const auto keep = [](const QString &name, const QByteArray &data) {
                        if (QFile out(name); !data.isEmpty() && out.open(QIODevice::WriteOnly)) {
                            out.write(data);
                        }
                    };
                    if (label) {
                        keep(picture, label->picture);
                        keep(scene, label->scene);
                    }
                    // Also if there was nothing, so that it is not read again.
                    QFile out(words);
                    if (out.open(QIODevice::WriteOnly)) {
                        out.write(label ? label->title.toUtf8() : QByteArray());
                    }
                }
                if (QFile in(words); in.open(QIODevice::ReadOnly)) {
                    if (const auto title = QString::fromUtf8(in.readAll()); !title.isEmpty()) {
                        game.title = title;
                    }
                }
                if (game.cover.isEmpty() && QFileInfo::exists(picture)) {
                    game.cover = picture;
                    game.stopgap = true;
                }
                if (QFileInfo::exists(scene)) {
                    game.scene = scene;
                }
            }
            games << game;
        }
    }
    return games;
}

void Games::refresh()
{
    if (Session::isSimulated()) {
        return;
    }
    if (m_looking) {
        m_again = true;
        return;
    }
    m_looking = true;
    Q_EMIT lookingChanged();
    const auto covers = QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation) + u"/pideck/covers"_s;
    m_worker.start([this, folders = where(), covers] {
        const auto found = scan(folders, covers, coverFolder());
        QMetaObject::invokeMethod(this, [this, found] {
            m_found = found;
            m_looking = false;
            Q_EMIT lookingChanged();
            show();
            if (std::exchange(m_again, false)) {
                refresh();
            }
        });
    });
}

void Games::show()
{
    QCollator collator(QLocale().language() == QLocale::C ? QLocale(QLocale::English) : QLocale());
    collator.setNumericMode(true);
    std::ranges::sort(m_found, [&collator](const Found &a, const Found &b) {
        const int by = collator.compare(a.title, b.title);
        return by != 0 ? by < 0 : a.path < b.path;
    });
    m_list.clear();
    m_consoles.clear();
    QStringList there;
    for (const auto &game : std::as_const(m_found)) {
        const auto *console = ::consoles::find(game.console);
        there << game.console;
        auto map = m_memory.value(game.path).toMap();
        map.insert(u"path"_s, game.path);
        map.insert(u"title"_s, game.title);
        map.insert(u"console"_s, game.console);
        map.insert(u"consoleName"_s, console ? console->name : QString());
        const auto address = [](const QString &file) {
            return file.isEmpty() ? QUrl() : file.startsWith("qrc:"_L1) ? QUrl(file) : QUrl::fromLocalFile(file);
        };
        map.insert(u"cover"_s, address(game.cover));
        map.insert(u"scene"_s, address(game.scene));
        m_list << map;
    }
    for (const auto &console : ::consoles::all()) {
        if (there.contains(console.id)) {
            m_consoles << QVariantMap{{u"id"_s, console.id}, {u"name"_s, console.name}};
        }
    }
    Q_EMIT listChanged();
}

QVariantMap Games::find(const QString &path) const
{
    for (const auto &one : m_list) {
        if (const auto map = one.toMap(); map.value(u"path"_s) == path) {
            return map;
        }
    }
    return {};
}

void Games::set(const QString &path, const QString &key, const QVariant &value)
{
    static const QStringList allowed{u"profile"_s, u"player"_s, u"pad"_s, u"favourite"_s};
    if (!allowed.contains(key) || path.isEmpty()) {
        return;
    }
    auto entry = m_memory.value(path).toMap();
    entry[key] = value;
    m_memory[path] = entry;
    save();
    show();
}

void Games::save()
{
    if (Session::isSimulated()) {
        return;
    }
    m_worker.start([memory = m_memory] { write(memoryFile(), memory); });
}

consoles::Place Games::place()
{
    const auto config = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation);
    const auto home = QDir::homePath();
    return {
        .command = [](const QString &name) { return QStandardPaths::findExecutable(name); },
        .flatpak =
            [home](const QString &id) {
                return QFileInfo::exists(u"/var/lib/flatpak/app/"_s + id)
                    || QFileInfo::exists(home + u"/.local/share/flatpak/app/"_s + id);
            },
        .cores = {config + u"/retroarch/cores"_s, u"/usr/lib/aarch64-linux-gnu/libretro"_s,
                  u"/usr/lib/x86_64-linux-gnu/libretro"_s, u"/usr/lib/libretro"_s},
        .flatpakCores = {home + u"/.var/app/org.libretro.RetroArch/config/retroarch/cores"_s},
    };
}

QVariantList Games::playersFor(const QString &console) const
{
    QVariantList list;
    const auto *known = ::consoles::find(console);
    if (!known) {
        return list;
    }
    const auto ids = Session::isSimulated() ? QStringList{u"ppsspp"_s, u"retroarch"_s} : ::consoles::available(*known, place());
    for (const auto &player : ::consoles::players()) {
        if (ids.contains(player.id)) {
            list << QVariantMap{{u"id"_s, player.id}, {u"name"_s, player.name}};
        }
    }
    return list;
}

void Games::start(const QString &path)
{
    const auto game = find(path);
    const auto *console = ::consoles::find(game.value(u"console"_s).toString());
    if (!console) {
        return;
    }
    if (Session::isSimulated()) {
        Q_EMIT missing(game, console->players.value(0, u"retroarch"_s), console->cores);
        return;
    }
    const auto launch = ::consoles::launch(*console, path, game.value(u"player"_s).toString(), place());
    if (!launch.ok()) {
        Q_EMIT missing(game, console->players.value(0, u"retroarch"_s), console->cores);
        return;
    }
    if (!run(launch, game, QFileInfo(path).path())) {
        Q_EMIT failed(game.value(u"title"_s).toString());
    }
}

bool Games::run(const consoles::Launch &launch, const QVariantMap &game, const QString &directory)
{
    qint64 pid = 0;
    if (!QProcess::startDetached(launch.program, launch.arguments, directory, &pid)) {
        return false;
    }
    const auto path = game.value(u"path"_s).toString();
    auto entry = m_memory.value(path).toMap();
    entry[u"last"_s] = QDateTime::currentMSecsSinceEpoch();
    m_memory[path] = entry;
    save();
    show();
    if (!m_running.isEmpty()) {
        // Another one takes over.
        if (m_paused) {
            setPaused(false);
        } else {
            count();
        }
    }
    m_running = {{u"path"_s, path}, {u"title"_s, game.value(u"title"_s)}, {u"entry"_s, launch.entry},
                 {u"console"_s, game.value(u"console"_s)}};
    Q_EMIT runningChanged();
    watch(pid, game);
    Q_EMIT started(game, launch.entry);
    return true;
}

/// Adds the time since the last look.
void Games::count()
{
    const auto path = m_running.value(u"path"_s).toString();
    const int now = int(m_time.elapsed() / 1000);
    auto entry = m_memory.value(path).toMap();
    const int more = now - std::exchange(m_counted, now);
    m_played += more;
    entry[u"seconds"_s] = entry.value(u"seconds"_s).toInt() + more;
    m_memory[path] = entry;
    save();
}

void Games::watch(qint64 pid, const QVariantMap &game)
{
    m_time.start();
    m_counted = 0;
    m_played = 0;
    m_pid = pid;
    m_end.reset();
    if (m_process >= 0) {
        ::close(m_process);
    }
    m_process = openProcess(pid);
    if (m_process < 0) {
        // Over already, or an old kernel.
        m_running.clear();
        Q_EMIT runningChanged();
        Q_EMIT finished(game, 0);
        return;
    }
    m_minute.start();
    m_end = std::make_unique<QSocketNotifier>(m_process, QSocketNotifier::Read);
    connect(m_end.get(), &QSocketNotifier::activated, this, [this, game] {
        m_end->setEnabled(false);
        ::close(std::exchange(m_process, -1));
        m_minute.stop();
        if (m_paused) {
            m_paused = false;
            m_signals.start([] { release(pausedFile()); });
            Q_EMIT pausedChanged();
        } else {
            count();
        }
        const int seconds = m_played;
        m_running.clear();
        Q_EMIT runningChanged();
        show();
        Q_EMIT finished(game, seconds);
    });
}
