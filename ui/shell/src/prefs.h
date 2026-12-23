// Choices that only concern the interface. Everything about the machine is
// kept by the daemon.
#pragma once

#include <QObject>
#include <QString>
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
    /// No mouse pointer while it is not moved.
    Q_PROPERTY(bool hidePointer MEMBER m_hidePointer NOTIFY changed)
    /// The quick menu can be pulled in from the right edge.
    Q_PROPERTY(bool edgeSwipe MEMBER m_edgeSwipe NOTIFY changed)
    /// Minutes without input until the screen gets dark, 0 for never.
    Q_PROPERTY(int dimAfter MEMBER m_dimAfter NOTIFY changed)
    /// Alias of the model the assistant uses, empty for the usual one.
    Q_PROPERTY(QString assistantModel MEMBER m_assistantModel NOTIFY changed)
    /// Warnings also show up over other programs.
    Q_PROPERTY(bool warnOutside MEMBER m_warnOutside NOTIFY changed)
    /// Open Pi-Deck after logging in.
    Q_PROPERTY(bool autostart MEMBER m_autostart NOTIFY changed)
    Q_PROPERTY(bool setupDone MEMBER m_setupDone NOTIFY changed)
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
    bool m_edgeSwipe = true;
    int m_dimAfter = 5;
    bool m_warnOutside = true;
    QString m_assistantModel;
    bool m_autostart = false;
    bool m_setupDone = false;
    int m_powerBank = 20'000;
    QString m_lastProgram;

    QVariantHash m_defaults;
    QVariantHash m_saved;
};
