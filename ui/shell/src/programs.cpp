#include "programs.h"

#include <QCoreApplication>
#include <QDir>
#include <QLocale>
#include <QProcess>
#include <QQmlEngine>
#include <QStandardPaths>
#include <QThreadPool>
#include <QUrl>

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
    connect(&m_delay, &QTimer::timeout, this, &Programs::scan);
    connect(&m_watcher, &QFileSystemWatcher::directoryChanged, &m_delay, qOverload<>(&QTimer::start));
    refresh();
}

void Programs::refresh()
{
    const auto known = m_watcher.directories();
    for (const auto &dir : dataDirs()) {
        if (const auto path = dir + u"/applications"_s; !known.contains(path) && QDir(path).exists()) {
            m_watcher.addPath(path);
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
            {u"windowClass"_s, p.windowClass},
        };
    }
    Q_EMIT listChanged();
}

QVariantMap Programs::of(const QString &program, const QString &app) const
{
    const auto at = launcher::match(m_programs, program, app);
    return at < 0 ? QVariantMap() : m_list.at(at).toMap();
}

void Programs::start(const QString &id)
{
    const auto found =
        std::find_if(m_programs.cbegin(), m_programs.cend(), [&id](const Program &p) { return p.id == id; });
    if (found == m_programs.cend()) {
        return;
    }
    auto arguments = found->command;
    if (found->terminal) {
        arguments.prepend(u"-e"_s);
        arguments.prepend(u"x-terminal-emulator"_s);
    }
    const auto program = arguments.takeFirst();
    const auto directory = found->directory.isEmpty() ? QDir::homePath() : found->directory;
    if (QProcess::startDetached(program, arguments, directory)) {
        Q_EMIT started(found->id, found->name);
    } else {
        Q_EMIT failed(found->name);
    }
}
