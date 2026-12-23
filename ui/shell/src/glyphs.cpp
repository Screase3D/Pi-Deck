#include "glyphs.h"

#include <QBuffer>
#include <QFile>
#include <QImageReader>

using namespace Qt::StringLiterals;

Glyphs::Glyphs()
    : QQuickImageProvider(QQuickImageProvider::Image)
{
}

QImage Glyphs::requestImage(const QString &id, QSize *size, const QSize &requested)
{
    const auto name = id.section(u'/', 0, 0);
    const auto colour = id.section(u'/', 1, 1);
    QFile file(u":/icons/%1.svg"_s.arg(name));
    if (!file.open(QIODevice::ReadOnly)) {
        qWarning("there is no icon %s in main.qml", qPrintable(name));
        return {};
    }
    auto drawing = file.readAll();
    drawing.replace("currentColor", (u'#' + colour).toUtf8());
    QBuffer buffer(&drawing);
    buffer.open(QIODevice::ReadOnly);
    QImageReader reader(&buffer, "svg");
    reader.setScaledSize(requested.isValid() && !requested.isEmpty() ? requested : QSize(24, 24));
    const auto image = reader.read();
    if (size) {
        *size = image.size();
    }
    return image;
}
