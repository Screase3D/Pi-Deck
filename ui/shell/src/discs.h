// Finds the title and the picture a PSP game brings along. Both come out of
// the user's own file, nothing is looked up anywhere.
#pragma once

#include <QByteArray>
#include <QString>
#include <optional>

namespace discs {

struct Label
{
    QString title;
    /// PNG, may be empty.
    QByteArray picture;
    /// The wide picture behind the menu of a PSP, may be empty.
    QByteArray scene;
};

/// Reads `.iso`, `.cso` and `.pbp`. Nothing if it is something else.
std::optional<Label> read(const QString &path);

/// Title out of a `PARAM.SFO`.
QString title(const QByteArray &sfo);

} // namespace discs
