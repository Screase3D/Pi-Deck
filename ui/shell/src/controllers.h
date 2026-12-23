// Controllers operate the interface like the arrow keys do.
#pragma once

#include <QFileSystemWatcher>
#include <QHash>
#include <QObject>
#include <QSocketNotifier>
#include <QStringList>
#include <QTimer>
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
    /// Turns buttons into keys. Off while a game wants them.
    Q_PROPERTY(bool steering READ steering WRITE setSteering NOTIFY steeringChanged)

public:
    static Controllers *create(QQmlEngine *, QJSEngine *);
    static Controllers *instance();
    ~Controllers() override;
    QStringList names() const;
    bool steering() const { return m_steering; }
    void setSteering(bool steering);

    /// What a button or an axis means for the interface.
    void feed(quint16 type, quint16 code, qint32 value, qint32 least = -32768, qint32 most = 32767);

Q_SIGNALS:
    void namesChanged();
    void steeringChanged();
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
};
