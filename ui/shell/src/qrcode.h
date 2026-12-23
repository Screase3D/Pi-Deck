// Turns a short text into a QR code, enough for an address.
#pragma once

#include <QByteArray>
#include <QImage>
#include <QList>
#include <QQuickImageProvider>

namespace qrcode {

/// One row per line of modules, each a string of 0 and 1. Empty if the text is
/// too long. Medium error correction, versions 1 to 10.
QList<QByteArray> encode(const QByteArray &text);

/// `image://qr/` and the text, percent encoded. One pixel per module with the
/// quiet zone around it.
class Provider : public QQuickImageProvider
{
public:
    Provider();
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override;
};

} // namespace qrcode
