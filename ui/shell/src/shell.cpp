#include "shell.h"

#include "glyphs.h"
#include "qrcode.h"
#include "navigator.h"
#include "prefs.h"
#include "thumbs.h"

#include <QCoreApplication>
#include <QDir>
#include <QFontDatabase>
#include <QLocale>
#include <QNetworkAccessManager>
#include <QNetworkDiskCache>
#include <QQmlApplicationEngine>
#include <QQmlNetworkAccessManagerFactory>
#include <QQuickWindow>
#include <QStandardPaths>
#include <QTranslator>

using namespace Qt::StringLiterals;

namespace {

/// Pictures of programs from the net. They hardly ever change, so they are
/// only fetched once.
class Network : public QQmlNetworkAccessManagerFactory
{
public:
    QNetworkAccessManager *create(QObject *parent) override
    {
        auto *network = new QNetworkAccessManager(parent);
        network->setRedirectPolicy(QNetworkRequest::NoLessSafeRedirectPolicy);
        network->setTransferTimeout(20'000);
        auto *cache = new QNetworkDiskCache(network);
        cache->setCacheDirectory(QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation) + u"/pideck/net"_s);
        cache->setMaximumCacheSize(96 * 1024 * 1024);
        network->setCache(cache);
        return network;
    }
};

} // namespace

// Generated for the QML module. Without a reference the linker would drop it.
extern void qml_register_types_PiDeck();

void shell::translate()
{
    if (const auto language = Prefs::storedLanguage(); language == "de"_L1) {
        QLocale::setDefault(QLocale(QLocale::German, QLocale::Germany));
    } else if (language == "en"_L1) {
        QLocale::setDefault(QLocale(QLocale::English, QLocale::UnitedKingdom));
    }
    const bool german = QLocale().language() == QLocale::German;
    auto *translator = new QTranslator(QCoreApplication::instance());
    if (translator->load(german ? u":/i18n/pideck_de.qm"_s : u":/i18n/pideck_en.qm"_s)) {
        QCoreApplication::installTranslator(translator);
    }
}

QQuickWindow *shell::open(QQmlApplicationEngine &engine, const QString &name)
{
    qml_register_types_PiDeck();
    const auto fonts = QDir(u":/fonts"_s).entryInfoList();
    for (const auto &font : fonts) {
        QFontDatabase::addApplicationFont(font.filePath());
    }
    engine.addImageProvider(u"glyph"_s, new Glyphs);
    engine.addImageProvider(u"qr"_s, new qrcode::Provider);
    engine.addImageProvider(u"thumb"_s, new thumbs::Provider);
    static Network network;
    engine.setNetworkAccessManagerFactory(&network);
    engine.addImportPath(u"qrc:/qt/qml"_s);
    engine.load(QUrl(u"qrc:/qt/qml/PiDeck/qml/%1.qml"_s.arg(name)));
    const auto roots = engine.rootObjects();
    auto *window = roots.isEmpty() ? nullptr : qobject_cast<QQuickWindow *>(roots.first());
    if (window) {
        Navigator::instance()->watch(window);
    }
    return window;
}
