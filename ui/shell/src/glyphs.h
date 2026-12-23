// Icons for the interface: `image://glyph/<name>/<colour>`. They are drawn in
// the size they are shown in, so they stay sharp.
#pragma once

#include <QQuickImageProvider>

class Glyphs : public QQuickImageProvider
{
public:
    Glyphs();
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override;
};
