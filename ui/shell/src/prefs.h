// Choices that only concern the interface. Everything about the machine is
// kept by the daemon.
#pragma once

#include <QObject>
#include <QString>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Prefs : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(QString accent READ accent WRITE setAccent NOTIFY accentChanged)
    Q_PROPERTY(bool setupDone READ setupDone WRITE setSetupDone NOTIFY setupDoneChanged)
    /// Capacity printed on the power bank in mAh.
    Q_PROPERTY(int powerBank READ powerBank WRITE setPowerBank NOTIFY powerBankChanged)
    /// Open Pi-Deck after logging in.
    Q_PROPERTY(bool autostart READ autostart WRITE setAutostart NOTIFY autostartChanged)
    /// Animations in the interface.
    Q_PROPERTY(bool motion READ motion WRITE setMotion NOTIFY motionChanged)
    /// Frame rate in the corner.
    Q_PROPERTY(bool frameRate READ frameRate WRITE setFrameRate NOTIFY frameRateChanged)
    /// Program started last, see `Programs`.
    Q_PROPERTY(QString lastProgram READ lastProgram WRITE setLastProgram NOTIFY lastProgramChanged)

public:
    static Prefs *create(QQmlEngine *, QJSEngine *);

    QString accent() const { return m_accent; }
    bool setupDone() const { return m_setupDone; }
    int powerBank() const { return m_powerBank; }
    bool autostart() const { return m_autostart; }
    bool motion() const { return m_motion; }
    bool frameRate() const { return m_frameRate; }
    QString lastProgram() const { return m_lastProgram; }
    void setAccent(const QString &accent);
    void setSetupDone(bool done);
    void setPowerBank(int mAh);
    void setAutostart(bool autostart);
    void setMotion(bool motion);
    void setFrameRate(bool shown);
    void setLastProgram(const QString &id);

Q_SIGNALS:
    void accentChanged();
    void setupDoneChanged();
    void powerBankChanged();
    void autostartChanged();
    void motionChanged();
    void frameRateChanged();
    void lastProgramChanged();

private:
    explicit Prefs(QObject *parent);

    QString m_accent;
    bool m_setupDone = false;
    int m_powerBank = 20'000;
    bool m_autostart = false;
    bool m_motion = true;
    bool m_frameRate = false;
    QString m_lastProgram;
};
