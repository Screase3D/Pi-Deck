// Which files belong to which console and what plays them.
#pragma once

#include <QList>
#include <QString>
#include <QStringList>
#include <functional>

namespace consoles {

struct Console
{
    QString id;
    /// The way people call it, the same in every language.
    QString name;
    /// Names of folders in small letters.
    QStringList folders;
    QStringList endings;
    /// Emulators of its own, the best one first.
    QStringList players;
    /// Cores for RetroArch, the best one first.
    QStringList cores;
    /// What the server with the covers calls it.
    QStringList systems = {};
};

struct Player
{
    QString id;
    QString name;
    QStringList commands;
    QString flatpak;
    QStringList arguments;
};

/// How a game is started.
struct Launch
{
    QString program;
    QStringList arguments;
    /// Name of the desktop file its windows belong to.
    QString entry;
    /// Id of the player, for example `retroarch`.
    QString player;
    bool ok() const { return !program.isEmpty(); }
};

/// Where players and cores are looked for.
struct Place
{
    /// Finds a program, empty if it is not there.
    std::function<QString(const QString &)> command;
    std::function<bool(const QString &)> flatpak;
    /// Directories with cores for the RetroArch of the system.
    QStringList cores;
    /// The same for the one from Flathub, which cannot see the others.
    QStringList flatpakCores;
};

const QList<Console> &all();
const Console *find(const QString &id);
const QList<Player> &players();

/// The console a file belongs to. The folder decides when the ending could
/// mean several ones. `folders` are the ones above it, the closest one last.
QString consoleOf(const QString &fileName, const QStringList &folders);

/// Players that are installed and can play this console.
QStringList available(const Console &console, const Place &place);

/// `wanted` is the player the user prefers, or empty.
Launch launch(const Console &console, const QString &file, const QString &wanted, const Place &place);

} // namespace consoles
