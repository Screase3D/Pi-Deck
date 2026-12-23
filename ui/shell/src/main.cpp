#include "daemon.h"
#include "navigator.h"
#include "session.h"

#include <QCommandLineParser>
#include <QDBusConnectionInterface>
#include <QDir>
#include <QFontDatabase>
#include <QGuiApplication>
#include <QLocale>
#include <QProcess>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#include <QScreen>
#include <QStandardPaths>
#include <QTimer>
#include <QTranslator>
#include <atomic>
#include <cstdio>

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

void loadFonts()
{
    const auto files = QDir(u":/fonts"_s).entryInfoList();
    for (const auto &file : files) {
        QFontDatabase::addApplicationFont(file.filePath());
    }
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
    QGuiApplication::setApplicationName(u"pideck-shell"_s);
    QGuiApplication::setApplicationDisplayName(u"Pi-Deck"_s);
    QGuiApplication::setApplicationVersion(QStringLiteral(PIDECK_VERSION));
    QGuiApplication::setDesktopFileName(u"io.github.screase3d.PiDeck"_s);

    QTranslator translator;
    if (QLocale().language() == QLocale::German && translator.load(u":/i18n/pideck_de.qm"_s)) {
        QCoreApplication::installTranslator(&translator);
    }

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
    parser.addOptions({simulate, windowed, screenshots, delay});
    parser.process(app);

    QProcess simulatedDaemon;
    if (parser.isSet(simulate)) {
        Session::setSimulated();
        Daemon::useSessionBus();
        if (!startSimulatedDaemon(simulatedDaemon)) {
            qWarning("pideckd was not found, there will be no readings");
        }
    }

    loadFonts();

    QQmlApplicationEngine engine;
    engine.addImportPath(u"qrc:/qt/qml"_s);
    QObject::connect(
        &engine, &QQmlApplicationEngine::objectCreationFailed, &app, [] { QCoreApplication::exit(1); },
        Qt::QueuedConnection);
    engine.load(QUrl(u"qrc:/qt/qml/PiDeck/qml/Main.qml"_s));
    auto *window = engine.rootObjects().isEmpty() ? nullptr : qobject_cast<QQuickWindow *>(engine.rootObjects().first());
    if (!window) {
        return 1;
    }
    Navigator::instance()->watch(window);

    const bool capture = parser.isSet(screenshots);
    const auto screen = window->screen()->size();
    if (!capture && !parser.isSet(windowed) && screen.height() <= 800) {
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
    return result;
}
