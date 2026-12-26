// Choices that only concern the interface. Everything about the machine is
// kept by the daemon.
#pragma once

#include <QObject>
#include <QString>
#include <QStringList>
#include <QVariantHash>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Prefs : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(QString accent MEMBER m_accent NOTIFY changed)
    /// `system`, `de` or `en`. Counts from the next start of the program.
    Q_PROPERTY(QString language MEMBER m_language NOTIFY changed)
    /// Animations in the interface.
    Q_PROPERTY(bool motion MEMBER m_motion NOTIFY changed)
    /// Frame rate in the corner.
    Q_PROPERTY(bool frameRate MEMBER m_frameRate NOTIFY changed)
    /// Reading next to the clock: `temperature`, `power`, `clock` or `fan`.
    Q_PROPERTY(QString headline MEMBER m_headline NOTIFY changed)
    /// Page that opens first.
    Q_PROPERTY(QString startPage MEMBER m_startPage NOTIFY changed)
    /// Programs of the catalogue that wait to be installed, also after a new
    /// start.
    Q_PROPERTY(QStringList waitingApps MEMBER m_waitingApps NOTIFY changed)
    /// What controllers do in other programs, see ControllerMaps.qml. JSON.
    Q_PROPERTY(QString controllerMaps MEMBER m_controllerMaps NOTIFY changed)
    /// In programs that are no games the controller is a mouse.
    Q_PROPERTY(bool controllerMouse MEMBER m_controllerMouse NOTIFY changed)
    Q_PROPERTY(qreal controllerSpeed MEMBER m_controllerSpeed NOTIFY changed)
    /// The lower and the right button change places in Pi-Deck.
    Q_PROPERTY(bool controllerSwap MEMBER m_controllerSwap NOTIFY changed)
    /// No mouse pointer while it is not moved.
    Q_PROPERTY(bool hidePointer MEMBER m_hidePointer NOTIFY changed)
    /// Files as tiles with large pictures instead of lines.
    Q_PROPERTY(bool fileTiles MEMBER m_fileTiles NOTIFY changed)
    /// The search and the files offer what was used last. Those opened from
    /// Pi-Deck, each with the second in front of it.
    Q_PROPERTY(bool recentFiles MEMBER m_recentFiles NOTIFY changed)
    Q_PROPERTY(QStringList openedFiles MEMBER m_openedFiles NOTIFY changed)
    /// Copied texts are kept until logging out.
    Q_PROPERTY(bool clipHistory MEMBER m_clipHistory NOTIFY changed)
    /// Texts that stay in the clipboard box, also after logging out.
    Q_PROPERTY(QStringList pinnedClips MEMBER m_pinnedClips NOTIFY changed)
    /// The last emojis and characters, and the colour of skin from 0 to 5.
    Q_PROPERTY(QStringList signs MEMBER m_signs NOTIFY changed)
    Q_PROPERTY(int signTone MEMBER m_signTone NOTIFY changed)
    /// Other programs become dark or bright as well.
    Q_PROPERTY(bool dressOthers MEMBER m_dressOthers NOTIFY changed)
    /// The quick menu can be pulled in from the right edge.
    Q_PROPERTY(bool edgeSwipe MEMBER m_edgeSwipe NOTIFY changed)
    /// A handle at the right edge of other programs leads back.
    Q_PROPERTY(bool edgeHandle MEMBER m_edgeHandle NOTIFY changed)
    /// Side of the handle and of the edge that pulls the quick menu in: `right`
    /// or `left`.
    Q_PROPERTY(QString edgeSide MEMBER m_edgeSide NOTIFY changed)
    /// `top`, `middle` or `bottom`.
    Q_PROPERTY(QString edgePlace MEMBER m_edgePlace NOTIFY changed)
    /// How far from the edge a touch counts, in pixels.
    Q_PROPERTY(int edgeWidth MEMBER m_edgeWidth NOTIFY changed)
    Q_PROPERTY(int edgeLength MEMBER m_edgeLength NOTIFY changed)
    /// `tap` or `swipe`.
    Q_PROPERTY(QString edgeWay MEMBER m_edgeWay NOTIFY changed)
    /// What the power button does: `ask`, `off` or `screen`.
    Q_PROPERTY(QString powerButton MEMBER m_powerButton NOTIFY changed)
    /// Keyboard and pointer in the own session. An empty layout is the one of
    /// the system.
    Q_PROPERTY(QString keyLayout MEMBER m_keyLayout NOTIFY changed)
    Q_PROPERTY(QString keyVariant MEMBER m_keyVariant NOTIFY changed)
    /// Characters per second and milliseconds before the first one.
    Q_PROPERTY(int keyRate MEMBER m_keyRate NOTIFY changed)
    Q_PROPERTY(int keyDelay MEMBER m_keyDelay NOTIFY changed)
    /// -1 to 1.
    Q_PROPERTY(qreal pointerSpeed MEMBER m_pointerSpeed NOTIFY changed)
    Q_PROPERTY(bool pointerSteady MEMBER m_pointerSteady NOTIFY changed)
    Q_PROPERTY(bool leftHanded MEMBER m_leftHanded NOTIFY changed)
    Q_PROPERTY(bool scrollNatural MEMBER m_scrollNatural NOTIFY changed)
    Q_PROPERTY(qreal scrollSpeed MEMBER m_scrollSpeed NOTIFY changed)
    /// A profile, or `keep`. Every game can have its own.
    Q_PROPERTY(QString gameProfile MEMBER m_gameProfile NOTIFY changed)
    /// A game stands still while something else is in front.
    Q_PROPERTY(bool pauseGames MEMBER m_pauseGames NOTIFY changed)
    /// Covers from the network, see covers.h.
    Q_PROPERTY(bool covers MEMBER m_covers NOTIFY changed)
    /// What it was before the game that runs now.
    Q_PROPERTY(QString profileBefore MEMBER m_profileBefore NOTIFY changed)
    /// Where games are, empty for the usual places.
    Q_PROPERTY(QStringList gameFolders MEMBER m_gameFolders NOTIFY changed)
    /// How games from another computer arrive, see `wishes` in streams.h.
    Q_PROPERTY(QString streamSize MEMBER m_streamSize NOTIFY changed)
    Q_PROPERTY(int streamFps MEMBER m_streamFps NOTIFY changed)
    Q_PROPERTY(int streamRate MEMBER m_streamRate NOTIFY changed)
    Q_PROPERTY(QString streamCodec MEMBER m_streamCodec NOTIFY changed)
    Q_PROPERTY(QString streamHost MEMBER m_streamHost NOTIFY changed)
    /// `dark`, `bright` or `day`, which is bright from 7 to 19 o'clock.
    Q_PROPERTY(QString look MEMBER m_look NOTIFY changed)
    /// In percent, for screens without a brightness of their own.
    Q_PROPERTY(int pictureLevel MEMBER m_pictureLevel NOTIFY changed)
    /// What `Tint.qml` does to the picture, in percent.
    Q_PROPERTY(int tintContrast MEMBER m_tintContrast NOTIFY changed)
    Q_PROPERTY(int tintBlack MEMBER m_tintBlack NOTIFY changed)
    Q_PROPERTY(int tintMid MEMBER m_tintMid NOTIFY changed)
    Q_PROPERTY(int tintRed MEMBER m_tintRed NOTIFY changed)
    Q_PROPERTY(int tintGreen MEMBER m_tintGreen NOTIFY changed)
    Q_PROPERTY(int tintBlue MEMBER m_tintBlue NOTIFY changed)
    Q_PROPERTY(int tintSaturation MEMBER m_tintSaturation NOTIFY changed)
    /// What the graphics hardware could do the last time, see `Desk::means`.
    /// Other windows of Pi-Deck do not get to know it on their own.
    Q_PROPERTY(QString tintMeans MEMBER m_tintMeans NOTIFY changed)
    /// Which one, `auto` or a kind of light, and how it is mounted.
    Q_PROPERTY(int cameraNumber MEMBER m_cameraNumber NOTIFY changed)
    Q_PROPERTY(QString cameraBalance MEMBER m_cameraBalance NOTIFY changed)
    Q_PROPERTY(int cameraTurn MEMBER m_cameraTurn NOTIFY changed)
    Q_PROPERTY(bool cameraMirrored MEMBER m_cameraMirrored NOTIFY changed)
    Q_PROPERTY(bool cameraSound MEMBER m_cameraSound NOTIFY changed)
    /// Seconds before a photo.
    Q_PROPERTY(int cameraTimer MEMBER m_cameraTimer NOTIFY changed)
    /// Asks for the password after the screen was off.
    Q_PROPERTY(bool lockAsleep MEMBER m_lockAsleep NOTIFY changed)
    /// The user knows what it takes to come back.
    Q_PROPERTY(bool lockKnown MEMBER m_lockKnown NOTIFY changed)
    /// See tunnels.h. Networks only by their ids.
    Q_PROPERTY(QString tunnelAway MEMBER m_tunnelAway NOTIFY changed)
    Q_PROPERTY(QStringList tunnelHomes MEMBER m_tunnelHomes NOTIFY changed)
    /// What arrives from a phone goes to the downloads, nothing is sorted.
    Q_PROPERTY(bool transferPlain MEMBER m_transferPlain NOTIFY changed)
    /// Other devices may see and use the deck, see remote.h.
    Q_PROPERTY(bool remote MEMBER m_remote NOTIFY changed)
    /// See backup.h.
    Q_PROPERTY(QString backupTarget MEMBER m_backupTarget NOTIFY changed)
    Q_PROPERTY(QStringList backupParts MEMBER m_backupParts NOTIFY changed)
    Q_PROPERTY(bool backupDaily MEMBER m_backupDaily NOTIFY changed)
    /// Program that opens whole projects, empty for the best one there is.
    Q_PROPERTY(QString editor MEMBER m_editor NOTIFY changed)
    /// Where to look for projects, empty for the usual places.
    Q_PROPERTY(QStringList projectFolders MEMBER m_projectFolders NOTIFY changed)
    /// Bits per second of the serial monitor.
    Q_PROPERTY(int serialSpeed MEMBER m_serialSpeed NOTIFY changed)
    /// `duckduckgo`, `startpage`, `google` or `wikipedia`.
    Q_PROPERTY(QString webSearch MEMBER m_webSearch NOTIFY changed)
    /// A controller operates the interface.
    Q_PROPERTY(bool controller MEMBER m_controller NOTIFY changed)
    /// Mounts sticks and cards that are plugged in.
    Q_PROPERTY(bool mountDrives MEMBER m_mountDrives NOTIFY changed)
    /// What both sides of the file manager show.
    Q_PROPERTY(QString paneLeft MEMBER m_paneLeft NOTIFY changed)
    Q_PROPERTY(QString paneRight MEMBER m_paneRight NOTIFY changed)
    /// Programs that start together with Pi-Deck.
    Q_PROPERTY(QStringList companions MEMBER m_companions NOTIFY changed)
    /// What is open comes back after switching on.
    Q_PROPERTY(bool reopen MEMBER m_reopen NOTIFY changed)
    /// Which programs that is, with their workspaces, as JSON.
    Q_PROPERTY(QString openBefore MEMBER m_openBefore NOTIFY changed)
    /// Messages of programs only go to the list.
    Q_PROPERTY(bool quiet MEMBER m_quiet NOTIFY changed)
    /// Readings on top of other programs.
    /// A bar with the time and the workspaces over programs.
    Q_PROPERTY(bool bar MEMBER m_bar NOTIFY changed)
    Q_PROPERTY(bool barBottom MEMBER m_barBottom NOTIFY changed)
    Q_PROPERTY(bool overlay MEMBER m_overlay NOTIFY changed)
    Q_PROPERTY(QStringList overlayItems MEMBER m_overlayItems NOTIFY changed)
    /// `top-left`, `top-right`, `bottom-left` or `bottom-right`.
    Q_PROPERTY(QString overlayCorner MEMBER m_overlayCorner NOTIFY changed)
    /// Warmer colours: `off`, `on` or `evening`.
    Q_PROPERTY(QString nightLight MEMBER m_nightLight NOTIFY changed)
    /// In Kelvin.
    Q_PROPERTY(int nightWarmth MEMBER m_nightWarmth NOTIFY changed)
    /// Hours of the day.
    Q_PROPERTY(int nightFrom MEMBER m_nightFrom NOTIFY changed)
    Q_PROPERTY(int nightUntil MEMBER m_nightUntil NOTIFY changed)
    /// Name of a scene, `daily`, `plain` or `own:` and the name of a picture.
    Q_PROPERTY(QString background MEMBER m_background NOTIFY changed)
    /// Which part of a tall picture is visible, 0 is the top and 1 the bottom.
    Q_PROPERTY(qreal backgroundCut MEMBER m_backgroundCut NOTIFY changed)
    /// The same for the lock screen, empty if it looks like the start page.
    Q_PROPERTY(QString lockBackground MEMBER m_lockBackground NOTIFY changed)
    Q_PROPERTY(qreal lockCut MEMBER m_lockCut NOTIFY changed)
    /// Card with readings on the start page.
    Q_PROPERTY(bool startCard MEMBER m_startCard NOTIFY changed)
    /// What it shows: `values` or `today`.
    Q_PROPERTY(QString startCardKind MEMBER m_startCardKind NOTIFY changed)
    /// A clock instead of a dark screen while nobody uses the deck.
    Q_PROPERTY(bool restClock MEMBER m_restClock NOTIFY changed)
    /// `digital`, `flip`, `analog`, `words` or `values`.
    Q_PROPERTY(QString restStyle MEMBER m_restStyle NOTIFY changed)
    /// Its colour, `accent`, `white` or `red`, and its strength in percent.
    Q_PROPERTY(QString restTone MEMBER m_restTone NOTIFY changed)
    Q_PROPERTY(int restGlow MEMBER m_restGlow NOTIFY changed)
    /// It was switched off here, so it stays off after a restart.
    Q_PROPERTY(bool bluetoothOff MEMBER m_bluetoothOff NOTIFY changed)
    /// Order of the programs there: `recent` or `name`. Pinned ones are first.
    Q_PROPERTY(QString startOrder MEMBER m_startOrder NOTIFY changed)
    /// Games and streams are among them, their ids begin with `game:`.
    Q_PROPERTY(bool startGames MEMBER m_startGames NOTIFY changed)
    Q_PROPERTY(QStringList pinned MEMBER m_pinned NOTIFY changed)
    /// Switches in the quick menu, see TileList.qml. Empty for the usual ones.
    Q_PROPERTY(QStringList tiles MEMBER m_tiles NOTIFY changed)
    /// Programs in the order they were used, the last one first.
    Q_PROPERTY(QStringList recent MEMBER m_recent NOTIFY changed)
    /// Minutes without input until the screen gets dark, 0 for never.
    Q_PROPERTY(int dimAfter MEMBER m_dimAfter NOTIFY changed)
    /// Minutes until the screen goes off, also over other programs, 0 for never.
    Q_PROPERTY(int offAfter MEMBER m_offAfter NOTIFY changed)
    /// Alias of the model the assistant uses, empty for the usual one.
    Q_PROPERTY(QString assistantModel MEMBER m_assistantModel NOTIFY changed)
    /// Warnings also show up over other programs.
    Q_PROPERTY(bool warnOutside MEMBER m_warnOutside NOTIFY changed)
    /// Open Pi-Deck after logging in.
    Q_PROPERTY(bool autostart MEMBER m_autostart NOTIFY changed)
    /// The way without a desktop was offered once.
    Q_PROPERTY(bool sessionOffered MEMBER m_sessionOffered NOTIFY changed)
    Q_PROPERTY(bool setupDone MEMBER m_setupDone NOTIFY changed)
    /// The version whose news were shown last.
    Q_PROPERTY(QString seenVersion MEMBER m_seenVersion NOTIFY changed)
    /// Capacity printed on the power bank in mAh.
    Q_PROPERTY(int powerBank MEMBER m_powerBank NOTIFY changed)
    /// Program started last, see `Programs`.
    Q_PROPERTY(QString lastProgram MEMBER m_lastProgram NOTIFY changed)

public:
    static Prefs *create(QQmlEngine *, QJSEngine *);
    /// Needed before there is an interface.
    static QString storedLanguage();
    /// Everything on the settings page as it was in the beginning.
    Q_INVOKABLE void reset();
    Q_INVOKABLE void pin(const QString &program, bool pinned);
    /// Remembers what was used last.
    Q_INVOKABLE void used(const QString &program);

Q_SIGNALS:
    void changed();

private:
    explicit Prefs(QObject *parent);
    QVariantHash values() const;
    void take(const QVariantHash &values);
    void save();

    QString m_accent = QStringLiteral("orange");
    QString m_language = QStringLiteral("system");
    bool m_motion = true;
    bool m_frameRate = false;
    QString m_headline = QStringLiteral("temperature");
    QString m_startPage = QStringLiteral("start");
    bool m_hidePointer = true;
    bool m_fileTiles = false;
    bool m_recentFiles = true;
    QStringList m_openedFiles;
    bool m_clipHistory = true;
    QStringList m_pinnedClips;
    QStringList m_signs;
    int m_signTone = 0;
    bool m_dressOthers = true;
    bool m_edgeSwipe = true;
    bool m_edgeHandle = true;
    QString m_edgeSide = QStringLiteral("right");
    QString m_edgePlace = QStringLiteral("middle");
    int m_edgeWidth = 20;
    int m_edgeLength = 150;
    QString m_edgeWay = QStringLiteral("tap");
    QString m_powerButton = QStringLiteral("ask");
    QString m_keyLayout;
    QString m_keyVariant;
    int m_keyRate = 25;
    int m_keyDelay = 450;
    qreal m_pointerSpeed = 0;
    bool m_pointerSteady = false;
    bool m_leftHanded = false;
    bool m_scrollNatural = false;
    qreal m_scrollSpeed = 1;
    QStringList m_companions;
    bool m_reopen = false;
    QString m_openBefore;
    bool m_mountDrives = true;
    QString m_gameProfile = QStringLiteral("turbo");
    bool m_pauseGames = true;
    bool m_covers = false;
    QString m_profileBefore;
    QStringList m_gameFolders;
    QString m_streamSize = QStringLiteral("720");
    int m_streamFps = 60;
    int m_streamRate = 20;
    QString m_streamCodec = QStringLiteral("auto");
    QString m_streamHost;
    QString m_look = QStringLiteral("dark");
    int m_pictureLevel = 100;
    int m_tintContrast = 0;
    int m_tintBlack = 0;
    int m_tintMid = 0;
    int m_tintRed = 100;
    int m_tintGreen = 100;
    int m_tintBlue = 100;
    int m_tintSaturation = 100;
    QString m_tintMeans;
    int m_cameraNumber = 0;
    QString m_cameraBalance = QStringLiteral("auto");
    int m_cameraTurn = 0;
    bool m_cameraMirrored = false;
    bool m_cameraSound = false;
    int m_cameraTimer = 0;
    bool m_lockAsleep = false;
    bool m_lockKnown = false;
    QString m_tunnelAway;
    QStringList m_tunnelHomes;
    bool m_transferPlain = false;
    bool m_remote = false;
    QString m_backupTarget;
    QStringList m_backupParts{QStringLiteral("games"), QStringLiteral("projects"), QStringLiteral("documents")};
    bool m_backupDaily = false;
    QString m_editor;
    QStringList m_projectFolders;
    int m_serialSpeed = 115200;
    QString m_webSearch = QStringLiteral("duckduckgo");
    bool m_controller = true;
    QString m_paneLeft;
    QString m_paneRight;
    bool m_quiet = false;
    bool m_bar = false;
    bool m_barBottom = false;
    bool m_overlay = false;
    QStringList m_overlayItems{QStringLiteral("clock"), QStringLiteral("temperature"), QStringLiteral("cpu"),
                               QStringLiteral("power")};
    QString m_overlayCorner = QStringLiteral("top-left");
    QString m_nightLight = QStringLiteral("off");
    int m_nightWarmth = 3800;
    int m_nightFrom = 20;
    int m_nightUntil = 7;
    QString m_background = QStringLiteral("sea");
    qreal m_backgroundCut = 0.5;
    QString m_lockBackground;
    qreal m_lockCut = 0.5;
    bool m_startCard = true;
    QString m_startCardKind = QStringLiteral("values");
    bool m_restClock = false;
    QString m_restStyle = QStringLiteral("digital");
    QString m_restTone = QStringLiteral("accent");
    int m_restGlow = 100;
    bool m_bluetoothOff = false;
    QString m_startOrder = QStringLiteral("recent");
    QStringList m_pinned;
    QStringList m_tiles;
    QStringList m_waitingApps;
    QString m_controllerMaps;
    bool m_controllerMouse = true;
    qreal m_controllerSpeed = 1;
    bool m_controllerSwap = false;
    bool m_startGames = true;
    QStringList m_recent;
    int m_offAfter = 0;
    int m_dimAfter = 5;
    bool m_warnOutside = true;
    QString m_assistantModel;
    bool m_autostart = false;
    bool m_setupDone = false;
    QString m_seenVersion;
    bool m_sessionOffered = false;
    int m_powerBank = 20'000;
    QString m_lastProgram;

    QVariantHash m_defaults;
    QVariantHash m_saved;
};
