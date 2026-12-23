// Volume of the current output, through the tool of PipeWire.
#pragma once

#include <QObject>
#include <QProcess>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Audio : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// False without PipeWire or without an output.
    Q_PROPERTY(bool available READ available NOTIFY changed)
    /// 0 to 1.
    Q_PROPERTY(qreal volume READ volume WRITE setVolume NOTIFY changed)
    Q_PROPERTY(bool muted READ muted WRITE setMuted NOTIFY changed)

public:
    static Audio *create(QQmlEngine *, QJSEngine *);
    bool available() const { return m_available; }
    qreal volume() const { return m_volume; }
    bool muted() const { return m_muted; }
    void setVolume(qreal volume);
    void setMuted(bool muted);
    /// Reads the volume again, other programs change it too.
    Q_INVOKABLE void refresh();

Q_SIGNALS:
    void changed();

private:
    explicit Audio(QObject *parent);
    void next();
    void read(const QString &answer);

    QProcess m_tool;
    bool m_available = false;
    bool m_muted = false;
    qreal m_volume = 0;
    // Only the last wish counts while the tool is still busy.
    bool m_volumeWanted = false;
    bool m_muteWanted = false;
    bool m_readWanted = false;
};
