#include "daemon.h"
#include "desk.h"
#include "session.h"
#include "shell.h"

#include <QCommandLineParser>
#include <QDBusConnectionInterface>
#include <QGuiApplication>
#include <QProcess>
#include <QQmlApplicationEngine>
#include <QThreadPool>
#include <QQuickWindow>
#include <QScreen>
#include <QStandardPaths>
#include <QTimer>
#include <atomic>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <thread>

using namespace Qt::StringLiterals;

namespace {

std::atomic<int> warnings = 0;
QtMessageHandler previousHandler = nullptr;

void countWarnings(QtMsgType type, const QMessageLogContext &context, const QString &message)
{
    if (type != QtDebugMsg && type != QtInfoMsg && message.contains(".qml"_L1)) {
        ++warnings;
    }
    previousHandler(type, context, message);
}

/// The daemon next to this program, otherwise the installed one.
bool startSimulatedDaemon(QProcess &process)
{
    if (QDBusConnection::sessionBus().interface()->isServiceRegistered(u"io.github.screase3d.PiDeck1"_s)) {
        return true;
    }
    auto program = QStandardPaths::findExecutable(u"pideckd"_s, {QCoreApplication::applicationDirPath()});
    if (program.isEmpty()) {
        program = QStandardPaths::findExecutable(u"pideckd"_s);
    }
    if (program.isEmpty()) {
        return false;
    }
    process.setProcessChannelMode(QProcess::ForwardedChannels);
    process.start(program, {u"--simulate"_s});
    return process.waitForStarted();
}

/// Shows every page once and stores what it looks like.
void takeScreenshots(QQuickWindow *window, const QString &directory, int delay)
{
    QVariant pages;
    QMetaObject::invokeMethod(window, "screenshotPages", Q_RETURN_ARG(QVariant, pages));
    auto *remaining = new QStringList(pages.toStringList());
    auto *timer = new QTimer(window);
    auto *shown = new QString;
    QObject::connect(timer, &QTimer::timeout, window, [=] {
        if (!shown->isEmpty()) {
            const auto file = u"%1/%2.png"_s.arg(directory, *shown);
            if (!window->grabWindow().save(file)) {
                qCritical("could not write %s", qPrintable(file));
                QCoreApplication::exit(2);
                return;
            }
        }
        if (remaining->isEmpty()) {
            QCoreApplication::exit(warnings > 0 ? 1 : 0);
            return;
        }
        *shown = remaining->takeFirst();
        QMetaObject::invokeMethod(window, "showForScreenshot", Q_ARG(QString, *shown));
    });
    timer->start(delay);
}

} // namespace

int main(int argc, char *argv[])
{
    // Works without a screen too, for example over SSH.
    if (argc == 2 && qstrcmp(argv[1], "--version") == 0) {
        std::puts("pideck-shell " PIDECK_VERSION);
        return 0;
    }
    previousHandler = qInstallMessageHandler(countWarnings);

    QGuiApplication app(argc, argv);
    // They mostly wait, for files, services or other programs.
    QThreadPool::globalInstance()->setMaxThreadCount(8);
    QGuiApplication::setApplicationName(u"pideck-shell"_s);
    QGuiApplication::setApplicationDisplayName(u"Pi-Deck"_s);
    QGuiApplication::setApplicationVersion(QStringLiteral(PIDECK_VERSION));
    QGuiApplication::setDesktopFileName(u"io.github.screase3d.PiDeck"_s);

    shell::translate();

    QCommandLineParser parser;
    parser.setApplicationDescription(QCoreApplication::translate("main", "Interface of the Pi-Deck"));
    parser.addHelpOption();
    parser.addVersionOption();
    const QCommandLineOption simulate(
        u"simulate"_s, QCoreApplication::translate("main", "Run without a Raspberry Pi, with invented readings."));
    const QCommandLineOption windowed(u"windowed"_s,
                                      QCoreApplication::translate("main", "Start in a window on small screens too."));
    QCommandLineOption screenshots(u"screenshots"_s, u"Save every page to a directory and quit."_s, u"directory"_s);
    screenshots.setFlags(QCommandLineOption::HiddenFromHelp);
    QCommandLineOption delay(u"screenshot-delay"_s, u"Milliseconds per page."_s, u"ms"_s, u"1500"_s);
    delay.setFlags(QCommandLineOption::HiddenFromHelp);
    const QCommandLineOption camera(u"camera"_s, QCoreApplication::translate("main", "Open only the camera."));
    parser.addOptions({simulate, windowed, camera, screenshots, delay});
    parser.process(app);
    const bool onlyCamera = parser.isSet(camera);
    if (onlyCamera) {
        // For the session it is a program like any other.
        QGuiApplication::setDesktopFileName(u"io.github.screase3d.PiDeck.Camera"_s);
    }

    QProcess simulatedDaemon;
    if (parser.isSet(simulate)) {
        Session::setSimulated();
        Daemon::useSessionBus();
        if (!onlyCamera && !startSimulatedDaemon(simulatedDaemon)) {
            qWarning("pideckd was not found, there will be no readings");
        }
    }

    QQmlApplicationEngine engine;
    auto *window = shell::open(engine, onlyCamera ? u"CameraWindow"_s : u"Main"_s);
    if (!window) {
        return 1;
    }

    const bool capture = parser.isSet(screenshots);
    const auto screen = window->screen()->size();
    if (!capture && !parser.isSet(windowed) && (Desk::isAlone() || screen.height() <= 800)) {
        window->showFullScreen();
    } else {
        window->show();
    }
    if (capture) {
        takeScreenshots(window, parser.value(screenshots), parser.value(delay).toInt());
    }

    const int result = QGuiApplication::exec();
    if (simulatedDaemon.state() != QProcess::NotRunning) {
        simulatedDaemon.terminate();
        simulatedDaemon.waitForFinished(3000);
    }
    // A NAS that has gone may hold on to a thread for minutes. Nobody wants to
    // wait that long to switch off.
    std::thread([result] {
        std::this_thread::sleep_for(std::chrono::seconds(4));
        std::_Exit(result);
    }).detach();
    return result;
}
