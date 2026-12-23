// Brightness of the screen. Plasma can also dim monitors on HDMI if they
// allow it, everywhere else the backlight of the kernel is used.
#pragma once

#include <QObject>
#include <QString>
#include <QTimer>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Backlight : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(bool available READ available NOTIFY changed)
    /// 0 to 1.
    Q_PROPERTY(qreal level READ level WRITE setLevel NOTIFY changed)

public:
    static Backlight *create(QQmlEngine *, QJSEngine *);
    bool available() const { return m_maximum > 0; }
    qreal level() const { return m_level; }
    void setLevel(qreal level);
    Q_INVOKABLE void refresh();
    /// Nearly dark, without forgetting the level.
    Q_INVOKABLE void rest(bool resting);

Q_SIGNALS:
    void changed();

private:
    explicit Backlight(QObject *parent);
    void askPlasma();
    void askKernel();
    void take(int value, int maximum);
    void send();

    enum class Way { None, Plasma, Kernel };
    Way m_way = Way::None;
    QString m_device;
    int m_maximum = 0;
    qreal m_level = 0;
    bool m_resting = false;
    QTimer m_send;
};
