// Finds and reads the programs installed on the system. No user interface
// here, so that it can run in the background and be tested on its own.
#pragma once

#include <QList>
#include <QString>
#include <QStringList>
#include <optional>

struct Program
{
    /// Name of the desktop file without its ending.
    QString id;
    QString name;
    QString comment;
    /// Path of the picture, empty if none was found.
    QString icon;
    /// What its windows call themselves, if that differs from the id.
    QString windowClass;
    QStringList command;
    /// The desktop file and the line in it that starts the program.
    QString file;
    QString exec;
    /// Kinds of files it opens.
    QStringList types;
    QString directory;
    bool terminal = false;
    bool game = false;
    /// What it is good for: `games`, `code`, `web`, `media`, `office`,
    /// `system` or `tools`.
    QString kind;
};

namespace launcher {

struct Place
{
    /// Directories with `applications` and `icons`, most important first.
    QStringList dataDirs;
    /// Such as `de_DE`.
    QString language;
    /// Names of the running desktop, some programs only fit to one.
    QStringList desktops;
};

/// Reads one desktop file. Nothing if it is hidden, broken or its program is
/// not installed.
std::optional<Program> read(const QString &file, const Place &place);

/// Splits an `Exec` line the way the desktop entry specification asks for.
/// Field codes for files become `targets`, which are put at the end if there is
/// none. Empty if the line is broken.
QStringList splitExec(const QString &exec, const QString &name, const QString &file, const QStringList &targets = {});

/// Path of an icon by its name.
QString findIcon(const QString &name, const QStringList &dataDirs);

/// Position of the program a window belongs to or -1. `started` is what was
/// started for it, `app` how the window calls itself.
qsizetype match(const QList<Program> &programs, const QString &started, const QString &app);

/// All programs, those that matter most on a handheld first.
QList<Program> scan(const Place &place);

} // namespace launcher
