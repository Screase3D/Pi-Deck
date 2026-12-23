#include "mimeapps.h"

#include <QFile>
#include <QSet>

using namespace Qt::StringLiterals;

namespace {

const auto section = u"[Default Applications]"_s;
const auto ending = u".desktop"_s;

} // namespace

QStringList mimeapps::files(const QStringList &configDirs, const QStringList &dataDirs, const QStringList &desktops)
{
    QStringList dirs = configDirs;
    for (const auto &dir : dataDirs) {
        dirs << dir + u"/applications"_s;
    }
    QStringList files;
    for (const auto &dir : std::as_const(dirs)) {
        for (const auto &desktop : desktops) {
            files << dir + u'/' + desktop.toLower() + u"-mimeapps.list"_s;
        }
        files << dir + u"/mimeapps.list"_s;
    }
    return files;
}

QStringList mimeapps::chosen(const QString &type, const QStringList &files)
{
    QStringList programs;
    for (const auto &name : files) {
        QFile file(name);
        if (!file.open(QIODevice::ReadOnly)) {
            continue;
        }
        bool inside = false;
        const auto lines = QString::fromUtf8(file.readAll()).split(u'\n');
        for (const auto &raw : lines) {
            const auto line = raw.trimmed();
            if (line.startsWith(u'[')) {
                inside = line == section;
            } else if (inside && line.startsWith(type + u'=')) {
                const auto found = line.sliced(type.size() + 1).split(u';', Qt::SkipEmptyParts);
                for (const auto &program : found) {
                    programs << (program.endsWith(ending) ? program.chopped(ending.size()) : program);
                }
            }
        }
    }
    return programs;
}

QString mimeapps::with(const QString &text, const QStringList &types, const QString &program)
{
    QStringList before;
    QStringList rest;
    QStringList *part = &before;
    bool found = false;
    const QSet<QString> wanted(types.cbegin(), types.cend());
    auto lines = text.split(u'\n');
    while (!lines.isEmpty() && lines.last().trimmed().isEmpty()) {
        lines.removeLast();
    }
    bool inside = false;
    for (const auto &line : std::as_const(lines)) {
        const auto plain = line.trimmed();
        if (plain.startsWith(u'[')) {
            inside = plain == section;
        }
        if (inside && wanted.contains(plain.section(u'=', 0, 0))) {
            continue;
        }
        *part << line;
        if (inside && !found) {
            // The new lines come right below the heading.
            found = true;
            part = &rest;
        }
    }
    if (!found) {
        if (!before.isEmpty()) {
            before << QString();
        }
        before << section;
    }
    for (const auto &type : types) {
        before << type + u'=' + program + ending;
    }
    return (before + rest).join(u'\n') + u'\n';
}
