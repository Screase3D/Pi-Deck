#include "shell.h"

#include "navigator.h"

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
    if (QLocale().language() != QLocale::German) {
        return;
    }
    auto *translator = new QTranslator(QCoreApplication::instance());
    if (translator->load(u":/i18n/pideck_de.qm"_s)) {
        QCoreApplication::installTranslator(translator);
    }
}

QQuickWindow *shell::open(QQmlApplicationEngine &engine)
{
    qml_register_types_PiDeck();
    const auto fonts = QDir(u":/fonts"_s).entryInfoList();
    for (const auto &font : fonts) {
        QFontDatabase::addApplicationFont(font.filePath());
    }
    engine.addImportPath(u"qrc:/qt/qml"_s);
    engine.load(QUrl(u"qrc:/qt/qml/PiDeck/qml/Main.qml"_s));
    const auto roots = engine.rootObjects();
    auto *window = roots.isEmpty() ? nullptr : qobject_cast<QQuickWindow *>(roots.first());
    if (window) {
        Navigator::instance()->watch(window);
    }
    return window;
}
