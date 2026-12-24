#include "consoles.h"

#include <QDir>
#include <QFileInfo>
#include <algorithm>

using namespace Qt::StringLiterals;

const QList<consoles::Console> &consoles::all()
{
    const auto words = [](const char *text) { return QString::fromLatin1(text).split(u' ', Qt::SkipEmptyParts); };
    static const QList<Console> list{
        {u"psp"_s, u"PSP"_s, words("psp"), words("iso cso pbp chd"), words("ppsspp"), words("ppsspp"),
         {u"Sony - PlayStation Portable"_s}},
        {u"gba"_s, u"GBA"_s, words("gba advance"), words("gba"), words("mgba"), words("mgba vbam gpsp"),
         {u"Nintendo - Game Boy Advance"_s}},
        {u"gb"_s, u"Game Boy"_s, words("gb gbc gameboy"), words("gb gbc"), words("mgba"), words("gambatte mgba sameboy"),
         {u"Nintendo - Game Boy"_s, u"Nintendo - Game Boy Color"_s}},
        {u"nds"_s, u"DS"_s, words("nds ds"), words("nds"), words("melonds desmume"), words("melonds desmume"),
         {u"Nintendo - Nintendo DS"_s}},
        {u"nes"_s, u"NES"_s, words("nes famicom"), words("nes fds"), {}, words("nestopia mesen fceumm quicknes"),
         {u"Nintendo - Nintendo Entertainment System"_s}},
        {u"snes"_s, u"SNES"_s, words("snes sfc supernes"), words("sfc smc"), {}, words("snes9x bsnes bsnes_mercury_balanced"),
         {u"Nintendo - Super Nintendo Entertainment System"_s}},
        {u"n64"_s, u"N64"_s, words("n64"), words("z64 n64 v64"), words("mupen64plus"), words("mupen64plus_next parallel_n64"),
         {u"Nintendo - Nintendo 64"_s}},
        {u"gc"_s, u"GameCube"_s, words("gc gamecube wii"), words("rvz gcm wbfs iso"), words("dolphin"), words("dolphin"),
         {u"Nintendo - GameCube"_s, u"Nintendo - Wii"_s}},
        {u"psx"_s, u"PlayStation"_s, words("psx ps1 playstation"), words("cue chd pbp m3u iso"), {}, words("pcsx_rearmed swanstation mednafen_psx"),
         {u"Sony - PlayStation"_s}},
        {u"md"_s, u"Mega Drive"_s, words("md megadrive genesis"), words("md gen smd"), {}, words("genesis_plus_gx picodrive"),
         {u"Sega - Mega Drive - Genesis"_s}},
        {u"sms"_s, u"Master System"_s, words("sms mastersystem"), words("sms"), {}, words("genesis_plus_gx picodrive"),
         {u"Sega - Master System - Mark III"_s}},
        {u"gg"_s, u"Game Gear"_s, words("gg gamegear"), words("gg"), {}, words("genesis_plus_gx"),
         {u"Sega - Game Gear"_s}},
        {u"dc"_s, u"Dreamcast"_s, words("dc dreamcast"), words("gdi cdi chd"), words("flycast"), words("flycast"),
         {u"Sega - Dreamcast"_s}},
        {u"saturn"_s, u"Saturn"_s, words("saturn"), words("cue chd"), {}, words("yabasanshiro mednafen_saturn"),
         {u"Sega - Saturn"_s}},
        {u"pce"_s, u"PC Engine"_s, words("pce pcengine tg16"), words("pce cue chd"), {}, words("mednafen_pce_fast"),
         {u"NEC - PC Engine - TurboGrafx 16"_s}},
        {u"arcade"_s, u"Arcade"_s, words("arcade mame fbneo neogeo"), words("zip"), {}, words("fbneo mame2003_plus")},
        {u"scummvm"_s, u"ScummVM"_s, words("scummvm"), words("scummvm"), words("scummvm"), words("scummvm"),
         {u"ScummVM"_s}},
    };
    return list;
}

const consoles::Console *consoles::find(const QString &id)
{
    const auto it = std::ranges::find_if(all(), [&id](const Console &c) { return c.id == id; });
    return it == all().cend() ? nullptr : &*it;
}

const QList<consoles::Player> &consoles::players()
{
    static const QList<Player> list{
        {u"ppsspp"_s, u"PPSSPP"_s, {u"PPSSPPSDL"_s, u"ppsspp"_s, u"PPSSPPQt"_s}, u"org.ppsspp.PPSSPP"_s, {u"--fullscreen"_s}},
        {u"mgba"_s, u"mGBA"_s, {u"mgba-qt"_s, u"mgba"_s}, u"io.mgba.mGBA"_s, {u"-f"_s}},
        {u"melonds"_s, u"melonDS"_s, {u"melonDS"_s}, u"net.kuribo64.melonDS"_s, {u"-f"_s}},
        {u"desmume"_s, u"DeSmuME"_s, {u"desmume"_s}, u"org.desmume.DeSmuME"_s, {}},
        {u"mupen64plus"_s, u"Mupen64Plus"_s, {u"mupen64plus"_s}, QString(), {u"--fullscreen"_s}},
        {u"dolphin"_s, u"Dolphin"_s, {u"dolphin-emu"_s}, u"org.DolphinEmu.dolphin-emu"_s, {u"-b"_s, u"-e"_s}},
        {u"flycast"_s, u"Flycast"_s, {u"flycast"_s}, u"org.flycast.Flycast"_s, {}},
        {u"scummvm"_s, u"ScummVM"_s, {u"scummvm"_s}, u"org.scummvm.ScummVM"_s, {u"--fullscreen"_s}},
        {u"retroarch"_s, u"RetroArch"_s, {u"retroarch"_s}, u"org.libretro.RetroArch"_s, {u"-f"_s}},
    };
    return list;
}

namespace {

const consoles::Player *playerOf(const QString &id)
{
    const auto &list = consoles::players();
    const auto it = std::ranges::find_if(list, [&id](const consoles::Player &p) { return p.id == id; });
    return it == list.cend() ? nullptr : &*it;
}

QString coreFor(const consoles::Console &console, const QStringList &directories)
{
    for (const auto &name : console.cores) {
        for (const auto &directory : directories) {
            if (const auto file = directory + u'/' + name + u"_libretro.so"_s; QFileInfo::exists(file)) {
                return file;
            }
        }
    }
    return {};
}

consoles::Launch with(const consoles::Player &player, const consoles::Console &console, const QString &file,
                      const consoles::Place &place)
{
    const bool retro = player.id == "retroarch"_L1;
    for (const auto &name : player.commands) {
        const auto program = place.command(name);
        if (program.isEmpty()) {
            continue;
        }
        auto arguments = player.arguments;
        if (retro) {
            const auto core = coreFor(console, place.cores);
            if (core.isEmpty()) {
                break;
            }
            arguments << u"-L"_s << core;
        }
        return {program, arguments << file, name, player.id};
    }
    if (player.flatpak.isEmpty() || !place.flatpak(player.flatpak)) {
        return {};
    }
    // It only sees what it is shown.
    QStringList arguments{u"run"_s, u"--filesystem="_s + QFileInfo(file).path() + u":ro"_s, player.flatpak};
    arguments << player.arguments;
    if (retro) {
        const auto core = coreFor(console, place.flatpakCores);
        if (core.isEmpty()) {
            return {};
        }
        arguments << u"-L"_s << core;
    }
    return {u"flatpak"_s, arguments << file, player.flatpak, player.id};
}

} // namespace

QString consoles::consoleOf(const QString &fileName, const QStringList &folders)
{
    const auto ending = QFileInfo(fileName).suffix().toLower();
    // The closest folder with a name we know wins.
    for (auto folder = folders.crbegin(); folder != folders.crend(); ++folder) {
        auto name = folder->toLower();
        name.remove(u' ').remove(u'-').remove(u'_');
        for (const auto &console : all()) {
            if (console.folders.contains(name)) {
                return console.endings.contains(ending) ? console.id : QString();
            }
        }
    }
    // Without a folder only endings that mean one thing.
    if (ending == "zip"_L1 || ending == "md"_L1) {
        return {};
    }
    QString found;
    for (const auto &console : all()) {
        if (console.endings.contains(ending)) {
            if (!found.isEmpty()) {
                return ending == "cso"_L1 ? u"psp"_s : QString();
            }
            found = console.id;
        }
    }
    return found;
}

QStringList consoles::available(const Console &console, const Place &place)
{
    QStringList ids;
    for (const auto &id : console.players + QStringList{u"retroarch"_s}) {
        const auto *player = playerOf(id);
        if (player && with(*player, console, u"/x"_s, place).ok()) {
            ids << id;
        }
    }
    return ids;
}

consoles::Launch consoles::launch(const Console &console, const QString &file, const QString &wanted, const Place &place)
{
    QStringList order = console.players;
    order << u"retroarch"_s;
    if (order.contains(wanted)) {
        order.removeAll(wanted);
        order.prepend(wanted);
    }
    for (const auto &id : std::as_const(order)) {
        if (const auto *player = playerOf(id)) {
            if (const auto found = with(*player, console, file, place); found.ok()) {
                return found;
            }
        }
    }
    return {};
}
