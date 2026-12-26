// The session around the interface. In a session of its own Pi-Deck is the
// whole user interface: a helper at its side tells about the windows of other
// programs, shows a handle to come back and asks for passwords.
#pragma once

#include <QElapsedTimer>
#include <QHash>
#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QVariantList>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Desk : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_CLASSINFO("D-Bus Interface", "io.github.screase3d.PiDeck.Shell")
    /// There is no desktop below.
    Q_PROPERTY(bool alone READ alone CONSTANT)
    /// Maps with `id`, `app`, `title`, `active`, `program` and `space`, the
    /// last used one first.
    Q_PROPERTY(QVariantList windows READ windows NOTIFY windowsChanged)
    /// Windows are in groups, of which only one is on the screen. Its number,
    /// and how many there are.
    Q_PROPERTY(int space READ space NOTIFY windowsChanged)
    Q_PROPERTY(int spaces READ spaces NOTIFY windowsChanged)
    /// Another program is about to come to the front. Whoever takes the focus
    /// in Pi-Deck now would bring it back again.
    Q_PROPERTY(bool leaving READ leaving NOTIFY leavingChanged)
    /// Small pictures of the windows from when they were last in front, a file
    /// for every id.
    Q_PROPERTY(QVariantMap pictures READ pictures NOTIFY picturesChanged)
    /// Ids of the two windows that share the screen, left and right, or empty.
    Q_PROPERTY(QVariantList pair READ pair NOTIFY pairChanged)
    /// Percent of the screen the left one of them has: 40, 50 or 60.
    Q_PROPERTY(int share READ share NOTIFY pairChanged)
    /// Texts that were copied in any program, the newest first.
    Q_PROPERTY(QStringList clips READ clips NOTIFY clipsChanged)
    /// Whether to keep them.
    Q_PROPERTY(bool keepsClips READ keepsClips WRITE setKeepsClips NOTIFY clipsChanged)
    /// `id`, `message`, `user` and `again` while somebody needs a password.
    Q_PROPERTY(QVariantMap question READ question NOTIFY questionChanged)
    /// The handle at the edge that leads back from other programs, see `Grip`
    /// in crates/pideck-session/src/link.rs.
    Q_PROPERTY(QVariantMap grip READ grip WRITE setGrip NOTIFY gripChanged)
    /// The handle turns red.
    Q_PROPERTY(bool alarm READ alarm WRITE setAlarm NOTIFY alarmChanged)
    /// `accent` and `quiet` for everything that lies on top of programs.
    Q_PROPERTY(QVariantMap look READ look WRITE setLook NOTIFY lookChanged)
    /// Readings on top of programs: `corner` and `readings` with `text` and
    /// `tone`. Empty to take them away.
    Q_PROPERTY(QVariantMap values READ values WRITE setValues NOTIFY valuesChanged)
    /// The bar along the edge, see `Bar` in crates/pideck-session/src/bar.rs.
    /// Empty to take it away.
    Q_PROPERTY(QVariantMap bar READ bar WRITE setBar NOTIFY barChanged)
    /// Colour temperature of the screen in Kelvin, 0 for its own.
    Q_PROPERTY(int warmth READ warmth WRITE setWarmth NOTIFY warmthChanged)
    /// What is changed about the picture, see `Colours` in
    /// crates/pideck-session/src/levels.rs.
    Q_PROPERTY(QVariantMap colours READ colours WRITE setColours NOTIFY coloursChanged)
    /// Levels on the HDMI cable: `now` and `next`, which is another one if the
    /// change has to wait for the next start. Both are `automatic`, `full` or `limited`. Empty if there is no choice.
    Q_PROPERTY(QVariantMap range READ range NOTIFY rangeChanged)
    /// What the graphics hardware can do about colours: `curves` and `matrix`.
    /// Empty until that is known.
    Q_PROPERTY(QVariantMap means READ means NOTIFY meansChanged)
    /// The keyboard on the screen.
    Q_PROPERTY(bool keyboard READ keyboard WRITE setKeyboard NOTIFY keyboardChanged)
    /// All screens. Maps with `name`, `title`, `on`, `scale`, `turn`, `mode` and
    /// `modes`, see crates/pideck-session/src/outputs.rs.
    Q_PROPERTY(QVariantList outputs READ outputs NOTIFY outputsChanged)
    /// Keyboard and pointer, see `Input` in crates/pideck-session/src/input.rs.
    Q_PROPERTY(QVariantMap input READ input WRITE setInput NOTIFY inputChanged)
    /// Touch buttons over a game, see `Layout` in crates/pideck-session/src/pad.rs.
    /// Empty to take them away.
    Q_PROPERTY(QVariantMap pad READ pad WRITE setPad NOTIFY padChanged)
    /// What real controllers do in the program in front, see `Mapping` in
    /// crates/pideck-session/src/gamepad.rs. Empty to leave them as they are.
    Q_PROPERTY(QVariantMap mapping READ mapping WRITE setMapping NOTIFY mappingChanged)
    /// Seconds without input until the screen goes off, also over other
    /// programs. 0 for never. A video that plays or a controller keeps it on.
    Q_PROPERTY(int restAfter READ restAfter WRITE setRestAfter NOTIFY restAfterChanged)
    /// Messages of programs, the newest first. Maps with `id`, `app`,
    /// `program`, `title`, `text`, `critical` and `time`.
    Q_PROPERTY(QVariantList notices READ notices NOTIFY noticesChanged)
    /// How many of them the user has not seen yet.
    Q_PROPERTY(int unread READ unread NOTIFY noticesChanged)

public:
    static Desk *create(QQmlEngine *, QJSEngine *);
    ~Desk() override;
    static bool isAlone();
    bool alone() const { return isAlone(); }
    QVariantList windows() const { return m_windows; }
    int space() const { return m_space; }
    bool leaving() const { return m_leaving.isActive(); }
    int spaces() const;
    QVariantMap pictures() const { return m_pictures; }
    QVariantList pair() const { return m_pair; }
    int share() const { return m_share; }
    QStringList clips() const { return m_clips; }
    bool keepsClips() const { return m_keepsClips; }
    void setKeepsClips(bool keeps);
    QVariantMap question() const { return m_question; }
    QVariantMap grip() const { return m_grip; }
    void setGrip(const QVariantMap &grip);
    bool alarm() const { return m_alarm; }
    void setAlarm(bool alarm);
    QVariantMap look() const { return m_look; }
    void setLook(const QVariantMap &look);
    QVariantMap values() const { return m_values; }
    void setValues(const QVariantMap &values);
    QVariantMap bar() const { return m_bar; }
    void setBar(const QVariantMap &bar);
    int warmth() const { return m_warmth; }
    QVariantMap colours() const { return m_colours; }
    void setColours(const QVariantMap &colours);
    QVariantMap range() const { return m_range; }
    QVariantMap means() const { return m_means; }
    Q_INVOKABLE void setRange(const QString &range);
    void setWarmth(int kelvin);
    bool keyboard() const { return m_keyboard; }
    void setKeyboard(bool shown);
    QVariantList outputs() const { return m_outputs; }
    QVariantMap input() const { return m_input; }
    void setInput(const QVariantMap &input);
    QVariantMap pad() const { return m_pad; }
    void setPad(const QVariantMap &pad);
    QVariantMap mapping() const { return m_mapping; }
    void setMapping(const QVariantMap &mapping);
    int restAfter() const { return m_restAfter; }
    void setRestAfter(int seconds);
    /// Something the compositor does not see was used, such as a controller.
    Q_INVOKABLE void used();
    /// To the front and to the quick menu.
    Q_INVOKABLE void openMenu();
    QVariantList notices() const { return m_notices; }
    int unread() const { return m_unread; }

    Q_INVOKABLE void activate(int window);
    /// Brings the window of a program back that is already open.
    Q_INVOKABLE bool resume(const QString &program);
    Q_INVOKABLE void close(int window);
    /// Two windows next to each other, and one on the whole screen again.
    /// `focus` is the one that goes on listening to the keyboard.
    Q_INVOKABLE void split(int left, int right, int focus, int share = 50);
    Q_INVOKABLE void fill(int window);
    /// Small in a corner above everything else, then to the next corner, and at
    /// the end large again.
    Q_INVOKABLE void makeSmall(int window);
    /// The small window goes away while something in Pi-Deck needs all of the
    /// screen.
    Q_INVOKABLE void makeRoom(bool clear);
    /// To another group of windows. The number after the last one is a new one.
    Q_INVOKABLE void go(int space);
    /// To the next one or the one before, alone or with the window in front.
    Q_INVOKABLE void step(int by, bool along = false);
    /// Puts a window into another group and stays here.
    Q_INVOKABLE void moveTo(int window, int space);
    /// Hands a text to all programs, or puts it into one window right away.
    Q_INVOKABLE void copy(const QString &text);
    Q_INVOKABLE void copyPicture(const QString &path);
    Q_INVOKABLE void paste(const QString &text, int window, bool terminal, bool typed = false);
    Q_INVOKABLE void dropClip(const QString &text);
    Q_INVOKABLE void clearClips();
    /// The window Pi-Deck came up over by a key. From then on it is up to the
    /// caller to go back there.
    Q_INVOKABLE int takeOrigin();
    /// The next new window belongs to this program.
    Q_INVOKABLE void expect(const QString &program);
    Q_INVOKABLE void answer(const QString &password);
    Q_INVOKABLE void refuse();
    /// Ends the session, back to the login screen.
    Q_INVOKABLE void logOut();
    /// Shows a bar for a moment.
    Q_INVOKABLE void showLevel(const QString &icon, qreal value, const QString &text);
    /// Saves a picture of the screen, the answer is `pictureTaken`. To `edit`
    /// it, Pi-Deck comes to the front with it.
    Q_INVOKABLE void takePicture(bool edit = false);
    /// Changes a screen with `on`, `scale`, `turn` and `mode`. Without `keep`
    /// only until it changes again.
    Q_INVOKABLE void arrange(const QString &name, const QVariantMap &wish, bool keep);
    /// Programs that open a window in the next seconds stay behind Pi-Deck.
    Q_INVOKABLE void stayInFront(int seconds);
    Q_INVOKABLE void readNotices();
    Q_INVOKABLE void dropNotice(int id);
    Q_INVOKABLE void clearNotices();
    /// The next input switches it on again.
    Q_INVOKABLE void screenOff();
    /// Back to the program that was in front before Pi-Deck came up by itself.
    Q_INVOKABLE void goBack();
    /// Pi-Deck has something to say that cannot wait, `goBack` ends it.
    Q_INVOKABLE void interrupt() { comeUp(); }
    /// Forgets that program.
    Q_INVOKABLE void stay();

public Q_SLOTS:
    /// Called over D-Bus by the key that leads home.
    Q_SCRIPTABLE void Home();
    /// The power button.
    Q_SCRIPTABLE void Power();
    /// A key that concerns the whole deck, such as `volume-up`.
    Q_SCRIPTABLE void Key(const QString &name);

Q_SIGNALS:
    void windowsChanged();
    void leavingChanged();
    void picturesChanged();
    void pairChanged();
    void clipsChanged();
    /// Any program has copied this, also while they are not kept.
    void copied(const QString &text);
    void questionChanged();
    void gripChanged();
    void alarmChanged();
    /// The key was pressed while the interface was already in front.
    void homePressed();
    void powerPressed();
    /// The user wants to close this window.
    void closing(int window);
    void keyPressed(const QString &name);
    void lookChanged();
    void valuesChanged();
    void barChanged();
    /// `title`, `spaces` or an item of the bar.
    void barTouched(const QString &id);
    void warmthChanged();
    void coloursChanged();
    void rangeChanged();
    void meansChanged();
    void keyboardChanged();
    void noticesChanged();
    void outputsChanged();
    void inputChanged();
    void padChanged();
    void mappingChanged();
    void restAfterChanged();
    /// A screen could not be changed.
    void arrangeFailed();
    void pictureTaken(const QString &path, bool saved, bool edit);
    void asleepChanged(bool asleep);
    /// The handle was touched, the interface comes to the front.
    void handleTouched();
    /// A program has opened its first window.
    void appeared(const QString &program);

private:
    explicit Desk(QObject *parent);
    void startHelper();
    void send(const QJsonValue &order);
    void read();
    void take(const QJsonObject &news);
    void comeUp();
    bool isInFront() const;
    void sendAll();
    void takeNotice(QVariantMap notice);
    void takeWindows(const QJsonArray &windows);
    void findPair();

    QProcess m_helper;
    QByteArray m_buffer;
    QTimer m_again;
    QVariantList m_windows;
    int m_space = 1;
    QVariantMap m_pictures;
    QVariantList m_pair;
    int m_share = 50;
    QStringList m_clips;
    bool m_keepsClips = true;
    QVariantMap m_question;
    QHash<int, QString> m_programs;
    QString m_expected;
    /// The next picture is to be edited.
    bool m_editing = false;
    QTimer m_patience;
    /// Runs until the other program is there, or for a moment at most.
    QTimer m_leaving;
    bool m_front = true;
    /// The window Pi-Deck has interrupted.
    int m_interrupted = 0;
    QVariantMap m_grip;
    bool m_alarm = false;
    QVariantMap m_look;
    QVariantMap m_values;
    QVariantMap m_bar;
    int m_warmth = 0;
    QVariantMap m_colours;
    QVariantMap m_range;
    QVariantMap m_means;
    bool m_keyboard = false;
    QVariantList m_outputs;
    QVariantMap m_input;
    QVariantMap m_pad;
    QVariantMap m_mapping;
    int m_restAfter = 0;
    bool m_asleep = false;
    /// Runs out when nobody has used a controller for long enough either.
    QTimer m_rest;
    QElapsedTimer m_lastUsed;
    QTimer m_holding;
    QVariantList m_notices;
    int m_unread = 0;
};
