// Small pictures of files, `image://thumb/<path>`. Every program shares them,
// see the Thumbnail Managing Standard of freedesktop.org.
#pragma once

#include <QImage>
#include <QQuickAsyncImageProvider>
#include <QString>
#include <QThreadPool>

namespace thumbs {

/// The picture of a file, from the cache or made now. Takes a while. Empty if
/// there is none, or if getting it would take too long.
QImage of(const QString &path);
/// Where the cache keeps the one of this file.
QString cached(const QString &path);

class Provider : public QQuickAsyncImageProvider
{
public:
    Provider();
    ~Provider() override;
    QQuickImageResponse *requestImageResponse(const QString &id, const QSize &wanted) override;

private:
    QThreadPool m_workers;
};

} // namespace thumbs
