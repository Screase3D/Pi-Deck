#include "launcher.h"

#include <QDir>
#include <QDirIterator>
#include <QFile>
#include <QFileInfo>
#include <QHash>
#include <QSet>
#include <QStandardPaths>
#include <QTextStream>
#include <algorithm>

using namespace Qt::StringLiterals;

namespace {

const auto ownId = u"io.github.screase3d.PiDeck"_s;

/// Parts of identifiers in the order the programs appear.
const QStringList preferred{
    u"ppsspp"_s,   u"retroarch"_s, u"es-de"_s,    u"emulationstation"_s, u"moonlight"_s, u"steamlink"_s,
    u"kodi"_s,     u"chromium"_s,  u"chrome"_s,   u"firefox"_s,          u"pcmanfm"_s,   u"thunar"_s,
    u"nautilus"_s, u"dolphin"_s,   u"konsole"_s,  u"terminal"_s,         u"foot"_s,      u"vlc"_s,
    u"pideck.camera"_s,
};

using Entry = QHash<QString, QString>;

/// The `[Desktop Entry]` group only.
Entry readEntry(const QString &path)
{
    QFile file(path);
    if (!file.open(QIODevice::ReadOnly | QIODevice::Text)) {
        return {};
    }
    Entry entry;
    bool inside = false;
    QTextStream text(&file);
    QString line;
    while (text.readLineInto(&line)) {
        if (line.startsWith(u'[')) {
            inside = line.trimmed() == "[Desktop Entry]"_L1;
        } else if (inside && !line.startsWith(u'#')) {
            const auto split = line.indexOf(u'=');
            if (split > 0) {
                entry.insert(line.first(split).trimmed(), line.sliced(split + 1).trimmed());
            }
        }
    }
    return entry;
}

/// Escapes that are valid in every string value.
QString unescape(const QString &value)
{
    QString out;
    for (qsizetype i = 0; i < value.size(); ++i) {
        if (value[i] != u'\\' || i + 1 == value.size()) {
            out += value[i];
            continue;
        }
        switch (value[++i].unicode()) {
        case u's': out += u' '; break;
        case u'n': out += u'\n'; break;
        case u't': out += u'\t'; break;
        case u'r': out += u'\r'; break;
        case u'\\': out += u'\\'; break;
        default: out += u'\\'; out += value[i];
        }
    }
    return out;
}

QString localized(const Entry &entry, const QString &key, const QString &language)
{
    // "de_DE" falls back to "de" and then to the text without a language.
    for (const auto &tag : {language, language.section(u'_', 0, 0)}) {
        if (const auto text = entry.value(u"%1[%2]"_s.arg(key, tag)); !text.isEmpty()) {
            return unescape(text);
        }
    }
    return unescape(entry.value(key));
}

bool isTrue(const Entry &entry, const QString &key)
{
    return entry.value(key) == "true"_L1;
}

/// What a program is good for, by the categories of its desktop file. The
/// first one that fits counts.
QString kindOf(const QStringList &categories)
{
    struct Kind
    {
        QString name;
        QStringList categories;
    };
    static const QList<Kind> kinds{
        {u"games"_s, {u"Game"_s}},
        {u"code"_s, {u"Development"_s, u"Electronics"_s, u"IDE"_s}},
        {u"web"_s, {u"Network"_s, u"WebBrowser"_s, u"Email"_s}},
        {u"media"_s, {u"AudioVideo"_s, u"Audio"_s, u"Video"_s, u"Graphics"_s, u"Photography"_s}},
        {u"system"_s, {u"System"_s, u"Settings"_s}},
        {u"office"_s, {u"Office"_s, u"Education"_s, u"Science"_s}},
    };
    for (const auto &kind : kinds) {
        if (std::ranges::any_of(kind.categories, [&](const auto &c) { return categories.contains(c); })) {
            return kind.name;
        }
    }
    return u"tools"_s;
}

/// A list such as `OnlyShowIn` contains one of the desktops.
bool names(const Entry &entry, const QString &key, const QStringList &desktops)
{
    const auto list = entry.value(key).split(u';', Qt::SkipEmptyParts);
    return std::any_of(desktops.cbegin(), desktops.cend(), [&list](const QString &d) { return list.contains(d); });
}

bool installed(const QString &program)
{
    return program.startsWith(u'/') ? QFileInfo(program).isExecutable()
                                    : !QStandardPaths::findExecutable(program).isEmpty();
}

qsizetype rank(const Program &program)
{
    const auto id = program.id.toLower();
    for (qsizetype i = 0; i < preferred.size(); ++i) {
        if (id.contains(preferred[i])) {
            return i;
        }
    }
    return preferred.size() + (program.game ? 0 : 1);
}

} // namespace

QStringList launcher::splitExec(const QString &exec, const QString &name, const QString &file,
                                const QStringList &targets)
{
    bool given = targets.isEmpty();
    const QString line = unescape(exec);
    QStringList words;
    QString word;
    bool started = false;
    bool quoted = false;
    for (qsizetype i = 0; i < line.size(); ++i) {
        const QChar c = line[i];
        const bool more = i + 1 < line.size();
        if (quoted) {
            if (c == u'"') {
                quoted = false;
            } else if (c == u'\\' && more) {
                word += line[++i];
            } else {
                word += c;
            }
        } else if (c == u'"') {
            quoted = true;
            started = true;
        } else if (c == u'\\' && more) {
            // Wine writes the paths of its programs this way.
            word += line[++i];
            started = true;
        } else if (c == u' ' || c == u'\t') {
            if (started) {
                words << word;
            }
            word.clear();
            started = false;
        } else if (c == u'%' && more) {
            const QChar code = line[++i];
            if (code == u'%') {
                word += u'%';
                started = true;
            } else if (code == u'c') {
                word += name;
                started = true;
            } else if (code == u'k') {
                word += file;
                started = true;
            } else if ((code == u'f' || code == u'u') && !targets.isEmpty()) {
                word += targets.first();
                started = given = true;
            } else if ((code == u'F' || code == u'U') && !targets.isEmpty()) {
                // Only allowed as a word of its own.
                words << targets;
                given = true;
            }
            // The others stand for icons.
        } else {
            word += c;
            started = true;
        }
    }
    if (quoted) {
        return {};
    }
    if (started) {
        words << word;
    }
    return given || words.isEmpty() ? words : words + targets;
}

QString launcher::findIcon(const QString &name, const QStringList &dataDirs)
{
    if (name.isEmpty()) {
        return {};
    }
    if (name.startsWith(u'/')) {
        return QFile::exists(name) ? name : QString();
    }
    static const QStringList themes{u"hicolor"_s, u"breeze"_s,  u"PiXtrix"_s, u"PiXflat"_s,
                                    u"Papirus"_s, u"Adwaita"_s, u"gnome"_s};
    // Breeze sorts by kind first, everybody else by size.
    static const QStringList places{u"scalable/apps"_s, u"256x256/apps"_s, u"192x192/apps"_s, u"128x128/apps"_s,
                                    u"96x96/apps"_s,    u"64x64/apps"_s,   u"48x48/apps"_s,   u"apps/64"_s,
                                    u"apps/48"_s,       u"apps/32"_s};
    for (const auto &dir : dataDirs) {
        for (const auto &theme : themes) {
            for (const auto &place : places) {
                for (const auto &ending : {".svg"_L1, ".png"_L1}) {
                    const auto path = dir + u"/icons/"_s + theme + u'/' + place + u'/' + name + ending;
                    if (QFile::exists(path)) {
                        return path;
                    }
                }
            }
        }
        for (const auto &ending : {".svg"_L1, ".png"_L1, ""_L1}) {
            const auto path = dir + u"/pixmaps/"_s + name + ending;
            if (QFileInfo(path).isFile()) {
                return path;
            }
        }
    }
    return {};
}

std::optional<Program> launcher::read(const QString &file, const Place &place)
{
    const auto entry = readEntry(file);
    if (entry.value(u"Type"_s) != "Application"_L1 || isTrue(entry, u"NoDisplay"_s) || isTrue(entry, u"Hidden"_s)
        || (entry.contains(u"OnlyShowIn"_s) && !names(entry, u"OnlyShowIn"_s, place.desktops))
        || names(entry, u"NotShowIn"_s, place.desktops)) {
        return {};
    }
    if (const auto test = entry.value(u"TryExec"_s); !test.isEmpty() && !installed(test)) {
        return {};
    }
    Program program;
    program.id = QFileInfo(file).completeBaseName();
    // One terminal is enough, these only make sense for experts.
    if (program.id.endsWith("footclient"_L1) || program.id.endsWith("foot-server"_L1)) {
        return {};
    }
    program.name = localized(entry, u"Name"_s, place.language);
    // Nobody looks for a foot.
    if (program.name == "Foot"_L1) {
        program.name = u"Terminal"_s;
    }
    program.comment = localized(entry, u"Comment"_s, place.language);
    program.file = file;
    program.exec = entry.value(u"Exec"_s);
    program.command = splitExec(program.exec, program.name, file);
    program.types = entry.value(u"MimeType"_s).split(u';', Qt::SkipEmptyParts);
    program.directory = entry.value(u"Path"_s);
    program.terminal = isTrue(entry, u"Terminal"_s);
    program.windowClass = entry.value(u"StartupWMClass"_s);
    program.kind = kindOf(entry.value(u"Categories"_s).split(u';', Qt::SkipEmptyParts));
    program.game = program.kind == "games"_L1;
    if (program.name.isEmpty() || program.command.isEmpty() || !installed(program.command.first())) {
        return {};
    }
    program.icon = findIcon(entry.value(u"Icon"_s), place.dataDirs);
    return program;
}

qsizetype launcher::match(const QList<Program> &programs, const QString &started, const QString &app)
{
    const auto find = [&programs](const auto &fits) {
        const auto it = std::find_if(programs.cbegin(), programs.cend(), fits);
        return it == programs.cend() ? -1 : it - programs.cbegin();
    };
    const auto same = [](const QString &a, const QString &b) {
        return !a.isEmpty() && a.compare(b, Qt::CaseInsensitive) == 0;
    };
    // From the surest sign to the vaguest.
    if (const auto at = find([&](const Program &p) { return p.id == started; }); at >= 0) {
        return at;
    }
    if (const auto at = find([&](const Program &p) { return same(p.id, app) || same(p.windowClass, app); }); at >= 0) {
        return at;
    }
    // `org.kde.dolphin` and `dolphin` are the same.
    return find([&](const Program &p) { return same(p.id.section(u'.', -1), app.section(u'.', -1)); });
}

QList<Program> launcher::scan(const Place &place)
{
    QList<Program> programs;
    // The first directory wins, that is how users override system files.
    QSet<QString> seen{ownId};
    for (const auto &dir : place.dataDirs) {
        const QDir top(dir + u"/applications"_s);
        QDirIterator files(top.path(), {u"*.desktop"_s}, QDir::Files, QDirIterator::Subdirectories);
        while (files.hasNext()) {
            const auto path = files.next();
            // Folders are part of the name, that is how others know them too.
            auto id = top.relativeFilePath(path).chopped(8);
            id.replace(u'/', u'-');
            if (seen.contains(id)) {
                continue;
            }
            seen.insert(id);
            if (auto program = read(path, place)) {
                program->id = id;
                programs << *program;
            }
        }
    }
    std::sort(programs.begin(), programs.end(), [](const Program &a, const Program &b) {
        const auto left = rank(a);
        const auto right = rank(b);
        return left != right ? left < right : a.name.compare(b.name, Qt::CaseInsensitive) < 0;
    });
    return programs;
}
