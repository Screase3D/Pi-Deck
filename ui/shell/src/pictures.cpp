#include "pictures.h"

#include <QCoreApplication>
#include <QDateTime>
#include <QDir>
#include <QFileInfo>
#include <QImageReader>
#include <QQmlEngine>
#include <QStandardPaths>
#include <QStorageInfo>
#include <QThreadPool>
#include <algorithm>

using namespace Qt::StringLiterals;

namespace {

// Enough for a screen with full HD.
constexpr int wide = 1920;
constexpr qsizetype most = 150;
constexpr int depth = 3;

QString directory()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + u"/pideck/backgrounds"_s;
}

QStringList endings()
{
    QStringList all;
    const auto formats = QImageReader::supportedImageFormats();
    for (const auto &format : {"jpg", "jpeg", "png", "webp"}) {
        if (formats.contains(format)) {
            all << u"*."_s + QLatin1StringView(format);
        }
    }
    return all;
}

void collect(const QString &path, const QStringList &filters, int levels, QFileInfoList &into)
{
    const QDir dir(path);
    into += dir.entryInfoList(filters, QDir::Files | QDir::Readable);
    if (levels > 0) {
        const auto below = dir.entryInfoList(QDir::Dirs | QDir::NoDotAndDotDot | QDir::NoSymLinks | QDir::Readable);
        for (const auto &one : below) {
            collect(one.filePath(), filters, levels - 1, into);
        }
    }
}

QStringList places()
{
    QStringList all;
    for (const auto place :
         {QStandardPaths::PicturesLocation, QStandardPaths::DownloadLocation, QStandardPaths::DesktopLocation}) {
        const auto path = QStandardPaths::writableLocation(place);
        if (path != QDir::homePath() && !all.contains(path)) {
            all << path;
        }
    }
    const auto volumes = QStorageInfo::mountedVolumes();
    for (const auto &volume : volumes) {
        if (volume.rootPath().startsWith("/media/"_L1) || volume.rootPath().startsWith("/run/media/"_L1)) {
            all << volume.rootPath();
        }
    }
    return all;
}

/// As large as needed. Tall ones lose their upper and lower part.
QImage fitting(const QString &file)
{
    QImageReader reader(file);
    reader.setAutoTransform(true);
    // The size on disk, before a phone's rotation is applied.
    const auto size = reader.size();
    const bool turned = reader.transformation() & QImageIOHandler::TransformationRotate90;
    const int across = turned ? size.height() : size.width();
    if (across > wide) {
        reader.setScaledSize(size * (qreal(wide) / across));
    }
    auto image = reader.read();
    if (image.height() > image.width()) {
        image = image.copy(0, (image.height() - image.width()) / 2, image.width(), image.width());
    }
    return image;
}

} // namespace

Pictures *Pictures::create(QQmlEngine *, QJSEngine *)
{
    static auto *pictures = new Pictures(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(pictures, QJSEngine::CppOwnership);
    return pictures;
}

Pictures::Pictures(QObject *parent)
    : QObject(parent)
{
    readOwn();
}

QUrl Pictures::url(const QString &name)
{
    return QUrl::fromLocalFile(directory() + u'/' + name);
}

void Pictures::readOwn()
{
    QThreadPool::globalInstance()->start([this] {
        const auto names = QDir(directory()).entryList({u"*.jpg"_s}, QDir::Files, QDir::Name | QDir::Reversed);
        QMetaObject::invokeMethod(this, [this, names] {
            m_own = names;
            Q_EMIT ownChanged();
        });
    });
}

void Pictures::look()
{
    if (m_looking) {
        return;
    }
    m_looking = true;
    Q_EMIT foundChanged();
    QThreadPool::globalInstance()->start([this] {
        QFileInfoList files;
        const auto filters = endings();
        for (const auto &place : places()) {
            collect(place, filters, depth, files);
        }
        std::sort(files.begin(), files.end(),
                  [](const QFileInfo &a, const QFileInfo &b) { return a.lastModified() > b.lastModified(); });
        QVariantList found;
        for (const auto &file : std::as_const(files)) {
            if (found.size() == most) {
                break;
            }
            // Icons and the like would only look blurred.
            const auto size = QImageReader(file.filePath()).size();
            if (size.width() >= 600 && size.height() >= 300) {
                found << QVariantMap{{u"url"_s, QUrl::fromLocalFile(file.filePath())},
                                     {u"name"_s, file.completeBaseName()},
                                     {u"folder"_s, file.dir().dirName()}};
            }
        }
        QMetaObject::invokeMethod(this, [this, found] {
            m_found = found;
            m_looking = false;
            Q_EMIT foundChanged();
        });
    });
}

void Pictures::add(const QUrl &picture)
{
    QThreadPool::globalInstance()->start([this, file = picture.toLocalFile()] {
        const auto image = fitting(file);
        // Sorts by age and is no old name again.
        const auto name = QDateTime::currentDateTime().toString(u"yyyyMMdd-HHmmss-zzz"_s) + u".jpg"_s;
        const bool done = !image.isNull() && QDir().mkpath(directory())
            && image.convertToFormat(QImage::Format_RGB32).save(directory() + u'/' + name, "JPG", 88);
        QMetaObject::invokeMethod(this, [this, done, name] {
            if (!done) {
                Q_EMIT failed();
                return;
            }
            m_own.prepend(name);
            Q_EMIT ownChanged();
            Q_EMIT added(name);
        });
    });
}

void Pictures::remove(const QString &name)
{
    if (m_own.removeOne(name)) {
        QThreadPool::globalInstance()->start([name] { QFile::remove(directory() + u'/' + name); });
        Q_EMIT ownChanged();
    }
}
