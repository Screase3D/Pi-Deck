// Which program opens what, in the files every desktop shares
// (https://specifications.freedesktop.org/mime-apps-spec). No user interface
// here, so that it can be tested on its own.
#pragma once

#include <QString>
#include <QStringList>

namespace mimeapps {

/// Files that may say something about it, the most important first.
QStringList files(const QStringList &configDirs, const QStringList &dataDirs, const QStringList &desktops);

/// Names of the desktop files for this type without their ending. The first
/// one that is installed counts.
QStringList chosen(const QString &type, const QStringList &files);

/// The text of such a file with this program for these types, everything else
/// stays as it is.
QString with(const QString &text, const QStringList &types, const QString &program);

} // namespace mimeapps
