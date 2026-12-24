#include "shell.h"

#include "glyphs.h"
#include "qrcode.h"
#include "navigator.h"
#include "prefs.h"

#include <QCoreApplication>
#include <QDir>
#include <QFontDatabase>
#include <QLocale>
#include <QQmlApplicationEngine>
#include <QQuickWindow>
#include <QTranslator>

using namespace Qt::StringLiterals;

// Generated for the QML module. Without a reference the linker would drop it.
extern void qml_register_types_PiDeck();

void shell::translate()
{
    if (const auto language = Prefs::storedLanguage(); language == "de"_L1) {
        QLocale::setDefault(QLocale(QLocale::German, QLocale::Germany));
    } else if (language == "en"_L1) {
        QLocale::setDefault(QLocale(QLocale::English, QLocale::UnitedKingdom));
    }
    if (QLocale().language() != QLocale::German) {
        return;
    }
    auto *translator = new QTranslator(QCoreApplication::instance());
    if (translator->load(u":/i18n/pideck_de.qm"_s)) {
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
    engine.addImportPath(u"qrc:/qt/qml"_s);
    engine.load(QUrl(u"qrc:/qt/qml/PiDeck/qml/%1.qml"_s.arg(name)));
    const auto roots = engine.rootObjects();
    auto *window = roots.isEmpty() ? nullptr : qobject_cast<QQuickWindow *>(roots.first());
    if (window) {
        Navigator::instance()->watch(window);
    }
    return window;
}
