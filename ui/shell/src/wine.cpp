#include "wine.h"

#include "session.h"

#include <QCoreApplication>
#include <QDir>
#include <QFileInfo>
#include <QQmlEngine>
#include <QStandardPaths>
#include <QThreadPool>
#include <utility>

using namespace Qt::StringLiterals;

namespace {

QString folder()
{
    const auto own = qEnvironmentVariable("WINEPREFIX");
    return own.isEmpty() ? QDir::homePath() + u"/.wine"_s : own;
}

} // namespace

Wine *Wine::instance()
{
    static auto *wine = new Wine(QCoreApplication::instance());
    return wine;
}

Wine *Wine::create(QQmlEngine *, QJSEngine *)
{
    QJSEngine::setObjectOwnership(instance(), QJSEngine::CppOwnership);
    return instance();
}

Wine::Wine(QObject *parent)
    : QObject(parent)
{
    if (Session::isSimulated()) {
        m_installed = m_ready = true;
        return;
    }
    m_boot.setProcessChannelMode(QProcess::ForwardedChannels);
    connect(&m_boot, &QProcess::finished, this, [this] {
        set(false);
        refresh();
        const auto next = std::exchange(m_next, {});
        // Its exit code says little, the folder says it all.
        if (!QFileInfo::exists(folder() + u"/system.reg"_s)) {
            Q_EMIT failed(u"prepare"_s);
        } else if (!next.isEmpty()) {
            start(next);
        }
    });
    connect(&m_boot, &QProcess::errorOccurred, this, [this](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart) {
            m_next.clear();
            set(false);
            Q_EMIT failed(u"start"_s);
        }
    });
    refresh();
}

Wine::~Wine()
{
    m_boot.disconnect(this);
}

QString Wine::drive()
{
    return folder() + u"/drive_c"_s;
}

bool Wine::isFor(const QString &path)
{
    const auto ending = QFileInfo(path).suffix().toLower();
    return ending == "exe"_L1 || ending == "msi"_L1 || ending == "lnk"_L1 || ending == "bat"_L1;
}

bool Wine::isThere()
{
    return Session::isSimulated() || !QStandardPaths::findExecutable(u"wine"_s).isEmpty();
}

QStringList Wine::command(const QString &path)
{
    // Works out by itself what an installer or a shortcut needs. Next to the
    // file, many programs look for the rest of them there.
    return {u"start"_s, u"/unix"_s, path};
}

void Wine::refresh()
{
    if (Session::isSimulated()) {
        return;
    }
    const bool installed = isThere();
    const bool ready = QFileInfo::exists(folder() + u"/system.reg"_s);
    if (installed != m_installed || ready != m_ready) {
        m_installed = installed;
        m_ready = ready;
        Q_EMIT changed();
    }
}

void Wine::set(bool busy)
{
    if (busy != m_busy) {
        m_busy = busy;
        Q_EMIT changed();
    }
}

void Wine::prepare(const QStringList &then)
{
    if (m_busy) {
        return;
    }
    m_next = then;
    set(true);
    Q_EMIT preparing();
    auto environment = QProcessEnvironment::systemEnvironment();
    // Without it, fetching the replacement for .NET got stuck in Hangover
    // 11.16. The notes of that release say so.
    environment.insert(u"WINEDEBUG"_s, u"wininet"_s);
    m_boot.setProcessEnvironment(environment);
    m_boot.start(u"wine"_s, {u"wineboot"_s, u"-u"_s});
}

void Wine::start(const QStringList &arguments)
{
    QProcess process;
    process.setProgram(u"wine"_s);
    process.setArguments(arguments);
    auto environment = QProcessEnvironment::systemEnvironment();
    // Hundreds of lines nobody reads, and they cost time.
    if (!environment.contains(u"WINEDEBUG"_s)) {
        environment.insert(u"WINEDEBUG"_s, u"-all"_s);
    }
    process.setProcessEnvironment(environment);
    const QFileInfo file(arguments.last());
    process.setWorkingDirectory(file.isAbsolute() ? file.path() : QDir::homePath());
    if (process.startDetached()) {
        Q_EMIT begun(file.isAbsolute() ? file.completeBaseName() : QString());
    } else {
        Q_EMIT failed(u"start"_s);
    }
}

void Wine::open(const QString &path)
{
    if (Session::isSimulated()) {
        return;
    }
    refresh();
    if (m_ready) {
        start(command(path));
    } else {
        prepare(command(path));
    }
}

void Wine::show(const QString &tool)
{
    if (Session::isSimulated()) {
        return;
    }
    refresh();
    const QStringList arguments{tool == "settings"_L1 ? u"winecfg"_s : u"uninstaller"_s};
    if (m_ready) {
        start(arguments);
    } else {
        prepare(arguments);
    }
}

void Wine::reset()
{
    if (Session::isSimulated() || m_busy) {
        return;
    }
    set(true);
    QThreadPool::globalInstance()->start([this, path = folder()] {
        // Ends everything that still runs in there.
        QProcess server;
        server.start(u"wineserver"_s, {u"-k"_s});
        server.waitForFinished(10'000);
        QDir(path).removeRecursively();
        // Entries of its programs lead nowhere now.
        const auto data = QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation);
        QDir(data + u"/applications/wine"_s).removeRecursively();
        QMetaObject::invokeMethod(this, [this] {
            set(false);
            refresh();
        });
    });
}
