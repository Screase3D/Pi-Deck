#include "thumbs.h"

#include "folder.h"

#include <QCryptographicHash>
#include <QDateTime>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QImageReader>
#include <QImageWriter>
#include <QProcess>
#include <QStandardPaths>
#include <QStorageInfo>
#include <QUrl>

#include <atomic>
#include <memory>

using namespace Qt::StringLiterals;

namespace {

/// The size called "large", which is also sharp on a tile.
constexpr int side = 256;
/// Reading more than that takes too long on the deck, or over the network.
constexpr qint64 mostHere = 60'000'000;
constexpr qint64 mostAway = 4'000'000;

QString place()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation) + u"/thumbnails"_s;
}

QByteArray address(const QString &path)
{
    return QUrl::fromLocalFile(path).toEncoded(QUrl::FullyEncoded);
}

bool isAway(const QString &path)
{
    static const QList<QByteArray> kinds{"cifs", "smb3", "nfs", "nfs4", "fuse.sshfs", "fuse.gvfsd-fuse", "fuse.rclone"};
    // Where the service puts the folders of a NAS.
    return path.startsWith("/media/pideck/"_L1) || kinds.contains(QStorageInfo(path).fileSystemType());
}

QImage ofPicture(const QString &path)
{
    QImageReader reader(path);
    reader.setAutoTransform(true);
    reader.setDecideFormatFromContent(true);
    // Large photos are read in a small size right away, where the format can
    // do that.
    if (const auto size = reader.size(); size.isValid() && std::max(size.width(), size.height()) > side) {
        reader.setScaledSize(size.scaled(side, side, Qt::KeepAspectRatio).expandedTo({1, 1}));
    }
    auto picture = reader.read();
    if (std::max(picture.width(), picture.height()) > side) {
        picture = picture.scaled(side, side, Qt::KeepAspectRatio, Qt::SmoothTransformation);
    }
    return picture;
}

QImage ofVideo(const QString &path)
{
    static const auto program = QStandardPaths::findExecutable(u"ffmpeg"_s);
    if (program.isEmpty()) {
        return {};
    }
    // A bit after the beginning, which is often black. Short ones have nothing
    // there, so the first picture has to do.
    for (const char *second : {"4", "0"}) {
        QProcess ffmpeg;
        ffmpeg.setProcessChannelMode(QProcess::SeparateChannels);
        ffmpeg.setStandardErrorFile(QProcess::nullDevice());
        ffmpeg.setStandardInputFile(QProcess::nullDevice());
        ffmpeg.start(program, {u"-v"_s, u"error"_s, u"-ss"_s, QString::fromLatin1(second), u"-i"_s, u"file:"_s + path, u"-frames:v"_s, u"1"_s, u"-an"_s,
                               u"-vf"_s, u"scale=256:256:force_original_aspect_ratio=decrease"_s, u"-threads"_s, u"1"_s, u"-f"_s, u"image2pipe"_s,
                               u"-c:v"_s, u"png"_s, u"-"_s});
        if (!ffmpeg.waitForFinished(8000)) {
            ffmpeg.kill();
            ffmpeg.waitForFinished(1000);
            return {};
        }
        if (const auto picture = QImage::fromData(ffmpeg.readAllStandardOutput(), "PNG"); !picture.isNull()) {
            return picture;
        }
    }
    return {};
}

void keep(const QString &file, const QString &path, const QString &time, QImage picture)
{
    const auto folder = QFileInfo(file).path();
    if (!QDir().mkpath(folder)) {
        return;
    }
    // They show what is in private folders.
    QFile::setPermissions(place(), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
    QFile::setPermissions(folder, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
    static std::atomic<int> counter = 0;
    const auto fresh = u"%1/pideck-%2-%3.png"_s.arg(folder).arg(QCoreApplication::applicationPid()).arg(++counter);
    {
        QFile out(fresh);
        if (!out.open(QIODevice::WriteOnly | QIODevice::NewOnly, QFile::ReadOwner | QFile::WriteOwner)) {
            return;
        }
        picture.setText(u"Thumb::URI"_s, QString::fromLatin1(address(path)));
        picture.setText(u"Thumb::MTime"_s, time);
        picture.setText(u"Software"_s, u"Pi-Deck"_s);
        QImageWriter writer(&out, "PNG");
        if (!writer.write(picture)) {
            out.remove();
            return;
        }
    }
    QFile::remove(file);
    if (!QFile::rename(fresh, file)) {
        QFile::remove(fresh);
    }
}

class Response : public QQuickImageResponse, public QRunnable
{
public:
    explicit Response(QString path)
        : m_path(std::move(path))
    {
        // QML deletes it as soon as nobody needs it.
        setAutoDelete(false);
    }
    void run() override
    {
        if (!m_stopped) {
            m_picture = thumbs::of(m_path);
        }
        if (m_picture.isNull()) {
            // That a file has none is not worth a message in the log.
            m_picture = QImage(1, 1, QImage::Format_ARGB32_Premultiplied);
            m_picture.fill(Qt::transparent);
        }
        Q_EMIT finished();
    }
    void cancel() override { m_stopped = true; }
    QQuickTextureFactory *textureFactory() const override { return QQuickTextureFactory::textureFactoryForImage(m_picture); }

private:
    QString m_path;
    QImage m_picture;
    std::atomic<bool> m_stopped = false;
};

} // namespace

QString thumbs::cached(const QString &path)
{
    return place() + u"/large/"_s + QString::fromLatin1(QCryptographicHash::hash(address(path), QCryptographicHash::Md5).toHex()) + u".png"_s;
}

QImage thumbs::of(const QString &path)
{
    const QFileInfo info(path);
    if (!info.isFile() || !info.isReadable()) {
        return {};
    }
    const auto time = QString::number(info.lastModified().toSecsSinceEpoch());
    const auto file = cached(path);
    if (QImageReader old(file, "PNG"); old.canRead() && old.text(u"Thumb::MTime"_s) == time) {
        if (const auto picture = old.read(); !picture.isNull()) {
            return picture;
        }
    }
    const auto kind = Folder::kindOf(info);
    const bool video = kind == "video"_L1;
    const bool away = isAway(path);
    // Of a film only a piece is read, but over the network even that takes long.
    if ((!video && kind != "image"_L1) || (video ? away : info.size() > (away ? mostAway : mostHere))) {
        return {};
    }
    const auto picture = video ? ofVideo(path) : ofPicture(path);
    // Not one of the thumbnails themselves.
    if (!picture.isNull() && !path.startsWith(place())) {
        keep(file, path, time, picture);
    }
    return picture;
}

thumbs::Provider::Provider()
{
    // The other cores belong to the user.
    m_workers.setMaxThreadCount(2);
}

thumbs::Provider::~Provider()
{
    m_workers.clear();
    m_workers.waitForDone();
}

QQuickImageResponse *thumbs::Provider::requestImageResponse(const QString &id, const QSize &)
{
    // The time behind the path only makes a changed file a new picture.
    auto *response = new Response(QUrl::fromPercentEncoding(id.section(u'?', 0, 0).toUtf8()));
    m_workers.start(response, 0);
    return response;
}
