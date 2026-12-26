#include "programs.h"

#include "desk.h"
#include "mimeapps.h"
#include "wine.h"

#include <QCoreApplication>
#include <QDir>
#include <QDirIterator>
#include <QFileInfo>
#include <QHash>
#include <QLocale>
#include <QMimeDatabase>
#include <QProcess>
#include <QQmlEngine>
#include <QSaveFile>
#include <QStandardPaths>
#include <QThreadPool>
#include <QUrl>
#include <algorithm>

using namespace Qt::StringLiterals;

namespace {

/// Flatpak only adds its directories to the environment at the next login.
QStringList dataDirs()
{
    auto dirs = QStandardPaths::standardLocations(QStandardPaths::GenericDataLocation);
    const auto home = QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation);
    for (const auto &dir : {home + u"/flatpak/exports/share"_s, u"/var/lib/flatpak/exports/share"_s}) {
        if (!dirs.contains(dir)) {
            dirs << dir;
        }
    }
    return dirs;
}

struct Kind
{
    QString name;
    /// The first one decides which programs are on offer.
    QStringList types;
};

QList<Kind> kinds()
{
    return {
        {u"web"_s, {u"x-scheme-handler/https"_s, u"x-scheme-handler/http"_s, u"text/html"_s, u"application/xhtml+xml"_s}},
        {u"folder"_s, {u"inode/directory"_s}},
        {u"text"_s,
         {u"text/plain"_s, u"text/markdown"_s, u"application/json"_s, u"application/xml"_s, u"text/x-python"_s,
          u"text/x-python3"_s, u"application/x-shellscript"_s, u"text/x-csrc"_s, u"text/x-c++src"_s, u"text/x-chdr"_s,
          u"text/css"_s, u"application/javascript"_s, u"text/javascript"_s, u"text/rust"_s, u"application/toml"_s,
          u"application/yaml"_s, u"text/x-log"_s}},
        {u"picture"_s,
         {u"image/png"_s, u"image/jpeg"_s, u"image/webp"_s, u"image/gif"_s, u"image/bmp"_s, u"image/svg+xml"_s,
          u"image/tiff"_s}},
        {u"video"_s,
         {u"video/mp4"_s, u"video/x-matroska"_s, u"video/webm"_s, u"video/quicktime"_s, u"video/x-msvideo"_s,
          u"video/mpeg"_s}},
        {u"music"_s, {u"audio/mpeg"_s, u"audio/flac"_s, u"audio/ogg"_s, u"audio/x-wav"_s, u"audio/mp4"_s, u"audio/x-vorbis+ogg"_s}},
        {u"pdf"_s, {u"application/pdf"_s}},
    };
}

/// What opens files as long as the user has chosen nothing, for all other
/// programs of the session. See dress.rs for the directory.
QString usualFile()
{
    const auto runtime = qEnvironmentVariable("XDG_RUNTIME_DIR");
    return runtime.isEmpty() ? QString() : runtime + u"/pideck/xdg/mimeapps.list"_s;
}

QStringList whereToLook()
{
    auto files = mimeapps::files(QStandardPaths::standardLocations(QStandardPaths::GenericConfigLocation), dataDirs(),
                                 qEnvironmentVariable("XDG_CURRENT_DESKTOP").split(u':', Qt::SkipEmptyParts));
    // Our own proposal is no choice.
    files.removeAll(usualFile());
    return files;
}

/// The simple ones first, those for the terminal last.
QStringList capable(const QList<Program> &programs, const QString &type)
{
    static const QStringList simple{u"org.xfce.mousepad"_s, u"org.kde.kwrite"_s, u"qimgv"_s, u"org.kde.gwenview"_s,
                                    u"io.github.celluloid_player.Celluloid"_s, u"vlc"_s, u"org.gnome.Evince"_s,
                                    u"org.kde.okular"_s, u"google-chrome"_s, u"chromium"_s};
    QList<std::pair<qsizetype, QString>> found;
    for (const auto &program : programs) {
        if (program.types.contains(type)) {
            const auto at = simple.indexOf(program.id);
            found << std::pair(program.terminal ? 1000 : at < 0 ? 100 : at, program.id);
        }
    }
    std::ranges::stable_sort(found, {}, &std::pair<qsizetype, QString>::first);
    QStringList ids;
    for (const auto &one : std::as_const(found)) {
        ids << one.second;
    }
    return ids;
}

/// Installed programs for the first of these types that has some, those the
/// user has chosen before the others.
QStringList able(const QList<Program> &programs, const QStringList &types)
{
    QStringList ids;
    for (const auto &type : types) {
        ids << mimeapps::chosen(type, whereToLook()) << capable(programs, type);
    }
    ids.removeDuplicates();
    ids.removeIf([&programs](const QString &id) {
        return std::none_of(programs.cbegin(), programs.cend(), [&id](const Program &p) { return p.id == id; });
    });
    return ids;
}

QStringList suitable(const QList<Program> &programs, const QString &path)
{
    const auto type = QMimeDatabase().mimeTypeForFile(path);
    auto types = QStringList{type.name()} + type.aliases() + type.allAncestors();
    // Everything is made of bytes, that does not help.
    types.removeAll(u"application/octet-stream"_s);
    return able(programs, types);
}

} // namespace

Programs *Programs::create(QQmlEngine *, QJSEngine *)
{
    static auto *programs = new Programs(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(programs, QJSEngine::CppOwnership);
    return programs;
}

Programs::Programs(QObject *parent)
    : QObject(parent)
{
    // Installing a package touches the directory many times.
    m_delay.setSingleShot(true);
    m_delay.setInterval(2000);
    connect(&m_delay, &QTimer::timeout, this, &Programs::refresh);
    connect(&m_watcher, &QFileSystemWatcher::directoryChanged, &m_delay, qOverload<>(&QTimer::start));
    refresh();
}

void Programs::refresh()
{
    const auto known = m_watcher.directories();
    for (const auto &dir : dataDirs()) {
        const auto path = dir + u"/applications"_s;
        if (!QDir(path).exists()) {
            continue;
        }
        QStringList paths{path};
        // Wine has a folder for every program.
        QDirIterator below(path, QDir::Dirs | QDir::NoDotAndDotDot, QDirIterator::Subdirectories);
        while (below.hasNext()) {
            paths << below.next();
        }
        for (const auto &one : std::as_const(paths)) {
            if (!known.contains(one)) {
                m_watcher.addPath(one);
            }
        }
    }
    scan();
}

void Programs::scan()
{
    QThreadPool::globalInstance()->start([this] {
        const auto found = launcher::scan({
            .dataDirs = dataDirs(),
            .language = QLocale().name(),
            .desktops = qEnvironmentVariable("XDG_CURRENT_DESKTOP").split(u':', Qt::SkipEmptyParts),
        });
        QMetaObject::invokeMethod(this, [this, found] { show(found); });
    });
}

void Programs::show(const QList<Program> &programs)
{
    m_programs = programs;
    m_list.clear();
    for (const auto &p : programs) {
        m_list << QVariantMap{
            {u"id"_s, p.id},
            {u"name"_s, p.name},
            {u"comment"_s, p.comment},
            {u"icon"_s, p.icon.isEmpty() ? QUrl() : QUrl::fromLocalFile(p.icon)},
            {u"game"_s, p.game},
            {u"kind"_s, p.kind},
            {u"windowClass"_s, p.windowClass},
        };
    }
    Q_EMIT listChanged();
    readOpeners();
}

QVariantMap Programs::of(const QString &program, const QString &app) const
{
    const auto at = launcher::match(m_programs, program, app);
    return at < 0 ? QVariantMap() : m_list.at(at).toMap();
}

const Program *Programs::find(const QString &id) const
{
    const auto found =
        std::find_if(m_programs.cbegin(), m_programs.cend(), [&id](const Program &p) { return p.id == id; });
    return found == m_programs.cend() ? nullptr : &*found;
}

void Programs::start(const QString &id)
{
    if (const auto *program = find(id)) {
        run(*program, {});
    }
}

void Programs::run(const Program &program, const QStringList &targets)
{
    auto arguments =
        targets.isEmpty() ? program.command : launcher::splitExec(program.exec, program.name, program.file, targets);
    if (program.terminal) {
        arguments.prepend(u"-e"_s);
        arguments.prepend(u"x-terminal-emulator"_s);
    }
    const auto command = arguments.takeFirst();
    const auto directory = program.directory.isEmpty() ? QDir::homePath() : program.directory;
    if (QProcess::startDetached(command, arguments, directory)) {
        Q_EMIT started(program.id, program.name);
    } else {
        Q_EMIT failed(program.name);
    }
}

// ------------------------------------------------------------- openers

void Programs::readOpeners()
{
    // A few small files, but reading is reading.
    QThreadPool::globalInstance()->start([this] {
        const auto where = whereToLook();
        QHash<QString, QStringList> chosen;
        for (const auto &kind : kinds()) {
            chosen.insert(kind.name, mimeapps::chosen(kind.types.first(), where));
        }
        QMetaObject::invokeMethod(this, [this, chosen] {
            QVariantList openers;
            QString proposal;
            for (const auto &kind : kinds()) {
                const auto options = capable(m_programs, kind.types.first());
                const auto usual = chosen.value(kind.name);
                const auto now = std::find_if(usual.cbegin(), usual.cend(),
                                              [&options](const QString &id) { return options.contains(id); });
                openers << QVariantMap{{u"kind"_s, kind.name},
                                       {u"options"_s, options},
                                       {u"chosen"_s, now != usual.cend() ? *now : options.value(0)}};
                if (now == usual.cend() && !options.isEmpty()) {
                    const auto *program = find(options.first());
                    QStringList types;
                    for (const auto &type : kind.types) {
                        if (program && program->types.contains(type)) {
                            types << type;
                        }
                    }
                    proposal = mimeapps::with(proposal, types, options.first());
                }
            }
            propose(proposal);
            if (openers != m_openers) {
                m_openers = openers;
                Q_EMIT openersChanged();
            }
        });
    });
}

void Programs::propose(const QString &text)
{
    const auto name = usualFile();
    if (!Desk::isAlone() || name.isEmpty() || text == m_proposal) {
        return;
    }
    m_proposal = text;
    QThreadPool::globalInstance()->start([name, text] {
        QDir().mkpath(QFileInfo(name).path());
        QSaveFile file(name);
        if (file.open(QIODevice::WriteOnly)) {
            file.write(text.toUtf8());
            file.commit();
        }
    });
}

void Programs::choose(const QString &kind, const QString &id)
{
    const auto *program = find(id);
    const auto all = kinds();
    const auto it = std::find_if(all.cbegin(), all.cend(), [&kind](const Kind &k) { return k.name == kind; });
    if (!program || it == all.cend()) {
        return;
    }
    QStringList types;
    for (const auto &type : it->types) {
        if (program->types.contains(type)) {
            types << type;
        }
    }
    QThreadPool::globalInstance()->start([this, types, id] {
        const auto name = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + u"/mimeapps.list"_s;
        QString text;
        if (QFile old(name); old.open(QIODevice::ReadOnly)) {
            text = QString::fromUtf8(old.readAll());
        }
        QSaveFile file(name);
        if (file.open(QIODevice::WriteOnly)) {
            file.write(mimeapps::with(text, types, id).toUtf8());
            file.commit();
        }
        QMetaObject::invokeMethod(this, &Programs::readOpeners);
    });
}

void Programs::openTerminal(const QString &directory)
{
    if (!QProcess::startDetached(u"x-terminal-emulator"_s, {}, directory)) {
        Q_EMIT failed(u"x-terminal-emulator"_s);
    }
}

void Programs::inTerminal(const QString &directory, const QStringList &command, bool stay)
{
    QStringList arguments{u"-e"_s};
    if (stay) {
        // The command stays a list, the shell only starts it.
        arguments << u"bash"_s << u"-c"_s << u"\"$@\"; exec bash"_s << u"bash"_s;
    }
    if (!QProcess::startDetached(u"x-terminal-emulator"_s, arguments + command, directory)) {
        Q_EMIT failed(u"x-terminal-emulator"_s);
    }
}

void Programs::runLine(const QString &line)
{
    inTerminal(QDir::homePath(), {u"bash"_s, u"-c"_s, u"eval \"$1\"; exec bash"_s, u"bash"_s, line});
}

void Programs::askSuitable(const QString &path)
{
    QThreadPool::globalInstance()->start([this, path, programs = m_programs] {
        const auto ids = suitable(programs, path);
        QMetaObject::invokeMethod(this, [this, path, ids] { Q_EMIT suited(path, ids); });
    });
}

void Programs::open(const QString &target, const QString &id)
{
    if (!id.isEmpty()) {
        if (const auto *program = find(id)) {
            run(*program, {target});
            Q_EMIT opened(target);
        }
        return;
    }
    const bool address = target.contains("://"_L1);
    // Wine hides its own entry, so that nobody starts it without a program.
    if (!address && Wine::isFor(target)) {
        if (Wine::isThere()) {
            Wine::instance()->open(target);
        } else {
            Q_EMIT windowsProgram(target);
        }
        return;
    }
    QThreadPool::globalInstance()->start([this, target, address, programs = m_programs] {
        const auto best = address ? able(programs, {u"x-scheme-handler/"_s + target.section(u':', 0, 0)})
                                  : suitable(programs, target);
        QMetaObject::invokeMethod(this, [this, target, address, best] {
            if (const auto *program = find(best.value(0))) {
                run(*program, {target});
                if (!address) {
                    Q_EMIT opened(target);
                }
            } else {
                Q_EMIT unknown(target);
            }
        });
    });
}
