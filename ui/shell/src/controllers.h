// Controllers operate the interface like the arrow keys do.
#pragma once

#include <QFileSystemWatcher>
#include <QHash>
#include <QObject>
#include <QSet>
#include <QSocketNotifier>
#include <QStringList>
#include <QTimer>
#include <QVariantList>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>
#include <linux/input.h>
#include <memory>

class QJSEngine;
class QQmlEngine;

class Controllers : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Those that are connected, without the touch buttons of Pi-Deck.
    Q_PROPERTY(QStringList names READ names NOTIFY namesChanged)
    /// The same as maps with `name` and `family`, which says what is written on
    /// the buttons: `xbox`, `playstation` or `nintendo`.
    Q_PROPERTY(QVariantList devices READ devices NOTIFY namesChanged)
    /// Turns buttons into keys. Off while a game wants them.
    Q_PROPERTY(bool steering READ steering WRITE setSteering NOTIFY steeringChanged)
    /// The lower and the right button change places in the interface, as on
    /// controllers of Nintendo.
    Q_PROPERTY(bool swapped MEMBER m_swapped NOTIFY steeringChanged)
    /// Keeps `hands` up to date. Only while somebody looks at them.
    Q_PROPERTY(bool watching READ watching WRITE setWatching NOTIFY handsChanged)
    /// What is held right now: `buttons`, by their place as in
    /// crates/pideck-session/src/gamepad.rs, `left` and `right` from -1 to 1,
    /// and `pull` with both triggers from 0 to 1.
    Q_PROPERTY(QVariantMap hands READ hands NOTIFY handsChanged)

public:
    static Controllers *create(QQmlEngine *, QJSEngine *);
    static Controllers *instance();
    ~Controllers() override;
    QStringList names() const;
    bool steering() const { return m_steering; }
    void setSteering(bool steering);
    QVariantList devices() const;
    bool watching() const { return m_watching; }
    void setWatching(bool watching);
    QVariantMap hands() const;

    /// How a controller numbers its buttons and axes.
    struct Shape
    {
        QString family = QStringLiteral("xbox");
        /// The code called north is really the upper one.
        bool trueNames = false;
        int rightX = ABS_RX;
        int rightY = ABS_RY;
        /// -1 if they are only buttons.
        int triggerL = ABS_Z;
        int triggerR = ABS_RZ;
    };
    static Shape shapeOf(int vendor, const QSet<int> &axes);
    /// The place of a button, or nothing.
    static QString place(const Shape &shape, quint16 code);

    /// What a button or an axis means for the interface.
    void feed(quint16 type, quint16 code, qint32 value, qint32 least = -32768, qint32 most = 32767);
    /// What it means for `hands`.
    void observe(const Shape &shape, quint16 type, quint16 code, qint32 value, qint32 least = -32768, qint32 most = 32767);

Q_SIGNALS:
    void namesChanged();
    void steeringChanged();
    void handsChanged();
    /// A button went down while somebody watches.
    void pressed(const QString &place);
    /// The button in the middle that leads home everywhere.
    void homePressed();
    /// Somebody plays, the screen should stay on.
    void used();

private:
    explicit Controllers(QObject *parent);
    struct Device
    {
        QString name;
        int file = -1;
        std::unique_ptr<QSocketNotifier> notifier;
        QHash<int, input_absinfo> axes;
        Shape shape;
        /// Made by Pi-Deck, only counts as a sign that somebody plays.
        bool hidden = false;
    };
    void look();
    void read(const QString &path);
    void drop(const QString &path);
    void press(int key, bool down, bool again = false);
    void steer(int axis, int direction);

    QHash<QString, std::shared_ptr<Device>> m_devices;
    QFileSystemWatcher m_watcher;
    QTimer m_soon;
    QTimer m_repeat;
    int m_held = 0;
    /// Direction of the horizontal and the vertical axis.
    int m_directions[2] = {0, 0};
    bool m_steering = false;
    bool m_swapped = false;
    bool m_watching = false;
    QStringList m_buttons;
    double m_sticks[4] = {0, 0, 0, 0};
    double m_pull[2] = {0, 0};
};
