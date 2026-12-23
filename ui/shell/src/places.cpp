#include "places.h"

#include <QCoreApplication>
#include <QDir>
#include <QQmlEngine>
#include <QStandardPaths>

using namespace Qt::StringLiterals;

Places *Places::create(QQmlEngine *, QJSEngine *)
{
    static auto *places = new Places(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(places, QJSEngine::CppOwnership);
    return places;
}

Places::Places(QObject *parent)
    : QObject(parent)
{
    const auto add = [this](const QString &id, const QString &icon, QStandardPaths::StandardLocation location) {
        const auto path = QStandardPaths::writableLocation(location);
        if (path != home() && QDir(path).exists()) {
            m_folders << QVariantMap{{u"id"_s, id}, {u"icon"_s, icon}, {u"path"_s, path}};
        }
    };
    add(u"downloads"_s, u"download"_s, QStandardPaths::DownloadLocation);
    add(u"documents"_s, u"text"_s, QStandardPaths::DocumentsLocation);
    add(u"pictures"_s, u"image"_s, QStandardPaths::PicturesLocation);
    add(u"music"_s, u"music"_s, QStandardPaths::MusicLocation);
    add(u"videos"_s, u"video"_s, QStandardPaths::MoviesLocation);
    add(u"desktop"_s, u"display"_s, QStandardPaths::DesktopLocation);
}

QString Places::home() const
{
    return QDir::homePath();
}
