// Cores for RetroArch as they come from its own server, and the settings files
// of emulators.
#pragma once

#include <QByteArray>
#include <QList>
#include <QString>
#include <QVariantMap>

namespace cores {

/// The name the server uses for this processor, empty if it has nothing for it.
QString processor();

/// One file out of a ZIP archive, checked. Empty if anything is wrong.
QByteArray unpack(const QByteArray &archive, const QByteArray &name);

/// Whether these bytes are a program library for this processor.
bool isLibrary(const QByteArray &data);

} // namespace cores

namespace settings {

struct Wish
{
    /// Empty for files without sections.
    QString section;
    QString key;
    QString value;
};

/// How a program writes a line.
enum class Style {
    /// `Key = value`
    Plain,
    /// `key = "value"`
    Quoted,
};

/// Null if it is not in there.
QString read(const QByteArray &text, const Wish &wish);

/// The same text with these values. Everything else stays as it is. A null
/// value takes the line away.
QByteArray write(const QByteArray &text, const QList<Wish> &wishes, Style style);

} // namespace settings
