#include "projects.h"

#include "session.h"

#include <QCoreApplication>
#include <QDir>
#include <QDirIterator>
#include <QFile>
#include <QFileInfo>
#include <QQmlEngine>
#include <QRegularExpression>
#include <QStandardPaths>
#include <algorithm>
#include <utility>

using namespace Qt::StringLiterals;

namespace {

/// Asks without changing anything. A project may bring settings along that
/// would start programs, those are switched off.
QByteArray ask(const QString &path, const QStringList &arguments)
{
    QProcess git;
    auto environment = QProcessEnvironment::systemEnvironment();
    environment.insert(u"GIT_OPTIONAL_LOCKS"_s, u"0"_s);
    environment.insert(u"LC_ALL"_s, u"C.UTF-8"_s);
    git.setProcessEnvironment(environment);
    git.start(u"git"_s, QStringList{u"-c"_s, u"core.fsmonitor=false"_s, u"-C"_s, path} + arguments);
    if (!git.waitForFinished(8000)) {
        git.kill();
        git.waitForFinished();
        return {};
    }
    return git.exitCode() == 0 ? git.readAllStandardOutput() : QByteArray();
}

} // namespace

Projects *Projects::create(QQmlEngine *, QJSEngine *)
{
    static auto *projects = new Projects(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(projects, QJSEngine::CppOwnership);
    return projects;
}

Projects::Projects(QObject *parent)
    : QObject(parent)
{
    m_worker.setMaxThreadCount(1);
    if (Session::isSimulated()) {
        const auto one = [](const QString &name, const QString &branch, int changes, int ahead, const QString &subject) {
            return QVariantMap{{u"path"_s, u"/home/deck/Projects/"_s + name}, {u"name"_s, name}, {u"branch"_s, branch},
                               {u"changes"_s, changes}, {u"ahead"_s, ahead}, {u"behind"_s, 0}, {u"remote"_s, true},
                               {u"subject"_s, subject}, {u"time"_s, 1'766'000'000'000.0}};
        };
        m_list = {one(u"weather-station"_s, u"main"_s, 3, 1, u"Read the sensor less often"_s),
                  one(u"pi-deck"_s, u"main"_s, 0, 0, u"Own icons"_s),
                  one(u"synth"_s, u"filters"_s, 12, 0, u"First sound"_s)};
        m_boards = {QVariantMap{{u"port"_s, u"/dev/ttyACM0"_s}, {u"name"_s, u"ESP32-S3"_s}}};
        m_tools = {u"git"_s, u"claude"_s, u"lazygit"_s, u"picocom"_s};
        return;
    }
    // Fetching asks for a password nobody could see.
    auto environment = QProcessEnvironment::systemEnvironment();
    environment.insert(u"GIT_TERMINAL_PROMPT"_s, u"0"_s);
    environment.insert(u"GIT_SSH_COMMAND"_s, u"ssh -o BatchMode=yes"_s);
    environment.insert(u"LC_ALL"_s, u"C.UTF-8"_s);
    m_git.setProcessEnvironment(environment);
}

Projects::~Projects()
{
    m_worker.waitForDone();
}

void Projects::setFolders(const QStringList &folders)
{
    if (folders != m_folders) {
        m_folders = folders;
        Q_EMIT foldersChanged();
        refresh();
    }
}

QStringList Projects::where() const
{
    if (!m_folders.isEmpty()) {
        return m_folders;
    }
    const auto home = QDir::homePath();
    QStringList usual;
    for (const auto &name : {u"/Projekte"_s, u"/Projects"_s, u"/projects"_s, u"/Code"_s, u"/code"_s, u"/git"_s, u"/src"_s,
                             u"/dev"_s, u"/repos"_s, u"/Arduino"_s}) {
        if (QFileInfo(home + name).isDir()) {
            usual << home + name;
        }
    }
    // What lies directly in the home directory counts too, but no deeper.
    usual << home;
    return usual;
}

QString Projects::home() const
{
    const auto places = where();
    return places.first() == QDir::homePath() ? QDir::homePath() + u'/' + tr("Projects") : places.first();
}

QStringList Projects::find(const QStringList &folders)
{
    QStringList found;
    const auto look = [&found](const auto &self, const QString &folder, int depth) -> void {
        if (QFileInfo::exists(folder + u"/.git"_s)) {
            found << folder;
            return;
        }
        if (depth == 0 || found.size() > 200) {
            return;
        }
        const auto below = QDir(folder).entryInfoList(QDir::Dirs | QDir::NoDotAndDotDot | QDir::NoSymLinks);
        for (const auto &one : below) {
            self(self, one.filePath(), depth - 1);
        }
    };
    for (const auto &folder : folders) {
        look(look, folder, folder == QDir::homePath() ? 1 : 3);
    }
    found.removeDuplicates();
    return found;
}

Projects::State Projects::parse(const QByteArray &status)
{
    State state;
    const auto lines = status.split('\n');
    for (const auto &line : lines) {
        if (line.startsWith("# branch.head ")) {
            state.branch = QString::fromUtf8(line.sliced(14));
        } else if (line.startsWith("# branch.upstream ")) {
            state.remote = true;
        } else if (line.startsWith("# branch.ab ")) {
            const auto counts = line.sliced(12).split(' ');
            state.ahead = counts.value(0).toInt();
            state.behind = -counts.value(1).toInt();
        } else if (!line.isEmpty() && !line.startsWith('#') && !line.startsWith('!')) {
            ++state.changes;
        }
    }
    return state;
}

void Projects::refresh()
{
    if (Session::isSimulated()) {
        return;
    }
    if (m_looking) {
        // Something has changed since it began.
        m_again = true;
        return;
    }
    m_looking = true;
    Q_EMIT lookingChanged();
    m_worker.start([this, folders = where()] {
        QStringList tools;
        for (const auto &name : {u"git"_s, u"claude"_s, u"lazygit"_s, u"picocom"_s}) {
            // The installer of Claude Code uses a place that is not in every path.
            if (!QStandardPaths::findExecutable(name).isEmpty()
                || !QStandardPaths::findExecutable(name, {QDir::homePath() + u"/.local/bin"_s}).isEmpty()) {
                tools << name;
            }
        }
        const bool git = tools.contains("git"_L1);
        QVariantList list;
        const auto paths = find(folders);
        for (const auto &path : paths) {
            const auto state = git ? parse(ask(path, {u"status"_s, u"--porcelain=v2"_s, u"--branch"_s})) : State();
            const auto last = git ? ask(path, {u"log"_s, u"-1"_s, u"--format=%ct%n%s"_s}).split('\n') : QByteArrayList();
            // Being worked on counts more than what was committed.
            const auto touched = QFileInfo(path + u"/.git/index"_s).lastModified().toMSecsSinceEpoch();
            list << QVariantMap{
                {u"path"_s, path},
                {u"name"_s, QFileInfo(path).fileName()},
                {u"branch"_s, state.branch},
                {u"changes"_s, state.changes},
                {u"ahead"_s, state.ahead},
                {u"behind"_s, state.behind},
                {u"remote"_s, state.remote},
                {u"subject"_s, QString::fromUtf8(last.value(1))},
                {u"time"_s, last.value(0).toDouble() * 1000},
                {u"touched"_s, qMax(double(touched), last.value(0).toDouble() * 1000)},
            };
        }
        std::ranges::stable_sort(list, [](const QVariant &a, const QVariant &b) {
            return a.toMap().value(u"touched"_s).toDouble() > b.toMap().value(u"touched"_s).toDouble();
        });
        QMetaObject::invokeMethod(this, [this, list, tools] {
            m_looking = false;
            m_list = list;
            m_tools = tools;
            Q_EMIT toolsChanged();
            Q_EMIT lookingChanged();
            Q_EMIT listChanged();
            if (std::exchange(m_again, false)) {
                refresh();
            }
        });
    });
}

void Projects::run(const QString &what, const QString &path, const QStringList &arguments)
{
    if (!m_busy.isEmpty()) {
        return;
    }
    m_busy = path;
    Q_EMIT busyChanged();
    m_git.disconnect(this);
    const auto over = [this, what, path](bool good) {
        m_busy.clear();
        Q_EMIT busyChanged();
        const auto name = QFileInfo(path).fileName();
        if (good) {
            Q_EMIT done(what, name, path);
        } else {
            const auto lines = QString::fromUtf8(m_git.readAllStandardError()).split(u'\n', Qt::SkipEmptyParts);
            auto text = lines.isEmpty() ? m_git.errorString() : lines.last();
            for (const auto &line : lines) {
                if (line.startsWith("fatal:"_L1) || line.startsWith("error:"_L1)) {
                    text = line.section(u": "_s, 1);
                    break;
                }
            }
            Q_EMIT failed(name, text);
        }
        refresh();
    };
    connect(&m_git, &QProcess::finished, this,
            [over](int code, QProcess::ExitStatus status) { over(code == 0 && status == QProcess::NormalExit); });
    connect(&m_git, &QProcess::errorOccurred, this, [over](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart) {
            over(false);
        }
    });
    m_git.start(u"git"_s, arguments);
}

void Projects::sync(const QString &path, const QString &what)
{
    if (Session::isSimulated()) {
        Q_EMIT done(what, QFileInfo(path).fileName(), path);
        return;
    }
    if (what == "pull"_L1) {
        // Never mixes anything by itself.
        run(what, path, {u"-C"_s, path, u"pull"_s, u"--ff-only"_s});
    } else if (what == "push"_L1) {
        run(what, path, {u"-C"_s, path, u"push"_s});
    } else {
        run(what, path, {u"-C"_s, path, u"fetch"_s});
    }
}

bool Projects::isAddress(const QString &address)
{
    // `ext::` and options would run something.
    static const QRegularExpression pattern(
        u"^(https://[\\w.-]+(:\\d+)?/[\\w./~+-]+|ssh://([\\w.-]+@)?[\\w.-]+(:\\d+)?/[\\w./~+-]+|[\\w.-]+@[\\w.-]+:[\\w./~+-]+)$"_s);
    return pattern.match(address).hasMatch() && !address.startsWith(u'-') && !address.contains(".."_L1);
}

QString Projects::nameOf(const QString &address)
{
    auto name = address;
    while (name.endsWith(u'/')) {
        name.chop(1);
    }
    name = name.section(QRegularExpression(u"[/:]"_s), -1);
    if (name.endsWith(".git"_L1)) {
        name.chop(4);
    }
    return name;
}

void Projects::clone(const QString &address)
{
    // `user/name` is what everybody calls a project on GitHub.
    static const QRegularExpression brief(u"^[\\w-]+/[\\w.-]+$"_s);
    const auto full = brief.match(address).hasMatch() ? u"https://github.com/"_s + address : address;
    const auto name = nameOf(full);
    if (!isAddress(full) || name.isEmpty()) {
        Q_EMIT failed(address, tr("This is not the address of a project."));
        return;
    }
    if (Session::isSimulated()) {
        Q_EMIT done(u"clone"_s, name, QString());
        return;
    }
    const auto path = home() + u'/' + name;
    if (QFileInfo::exists(path)) {
        Q_EMIT failed(name, tr("This folder is already there."));
        return;
    }
    QDir().mkpath(home());
    run(u"clone"_s, path, {u"clone"_s, u"--"_s, full, path});
}

void Projects::make(const QString &name)
{
    const auto path = home() + u'/' + name;
    if (name.isEmpty() || name.contains(u'/') || name.startsWith(u'.') || name.startsWith(u'-')) {
        Q_EMIT failed(name, tr("This name is not possible."));
    } else if (Session::isSimulated()) {
        Q_EMIT done(u"make"_s, name, path);
    } else if (QFileInfo::exists(path)) {
        Q_EMIT failed(name, tr("This folder is already there."));
    } else if (!QDir().mkpath(path)) {
        Q_EMIT failed(name, tr("The folder could not be created here."));
    } else {
        run(u"make"_s, path, {u"init"_s, u"--"_s, path});
    }
}

void Projects::lookForBoards()
{
    if (Session::isSimulated()) {
        return;
    }
    m_worker.start([this] {
        QVariantList boards;
        // Names like `usb-Espressif_USB_JTAG_serial_debug_unit_F4:12-if00`.
        const auto links = QDir(u"/dev/serial/by-id"_s).entryInfoList(QDir::Files | QDir::System | QDir::NoDotAndDotDot);
        for (const auto &link : links) {
            auto name = link.fileName();
            name.remove(QRegularExpression(u"^usb-"_s)).remove(QRegularExpression(u"-if\\d+.*$"_s));
            const auto port = link.canonicalFilePath();
            const auto product = QFile::symLinkTarget(u"/sys/class/tty/"_s + QFileInfo(port).fileName() + u"/device"_s);
            // The device itself knows its name best.
            for (const auto &up : {u"/../product"_s, u"/../../product"_s}) {
                QFile file(product + up);
                if (file.open(QIODevice::ReadOnly)) {
                    if (const auto text = QString::fromUtf8(file.readAll()).trimmed(); !text.isEmpty()) {
                        name = text;
                        break;
                    }
                }
            }
            boards << QVariantMap{{u"port"_s, port}, {u"name"_s, name.replace(u'_', u' ')}};
        }
        QMetaObject::invokeMethod(this, [this, boards] {
            if (boards != m_boards) {
                m_boards = boards;
                Q_EMIT boardsChanged();
            }
        });
    });
}
