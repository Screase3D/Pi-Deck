// What the interface asks of the desktop session it runs in.
#pragma once

#include <QColor>
#include <QHash>
#include <QObject>
#include <QStringList>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Session : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(QString version READ version CONSTANT)
    Q_PROPERTY(bool simulated READ simulated CONSTANT)
    /// The own session has just begun, this program was not started again.
    Q_PROPERTY(bool own READ own CONSTANT)
    Q_PROPERTY(bool firstStart READ firstStart CONSTANT)
    Q_PROPERTY(bool touch READ touch NOTIFY inputChanged)
    /// Something is going on that must not be cut off. Switching off and
    /// restarting only lead to `heldBack` then.
    Q_PROPERTY(bool held MEMBER m_held NOTIFY heldChanged)

public:
    static void setSimulated();
    static bool isSimulated();
    static Session *create(QQmlEngine *, QJSEngine *);

    QString version() const;
    bool simulated() const;
    /// The session belongs to Pi-Deck, there is no desktop.
    bool own() const { return qEnvironmentVariableIsSet("PIDECK_SESSION"); }
    bool firstStart() const { return qgetenv("PIDECK_SESSION") == "first"; }
    /// A touchscreen is connected.
    bool touch() const;

    /// The text in the clipboard. Only the program in front can read it.
    Q_INVOKABLE static QString clipboard();
    /// Puts a text into the clipboard.
    Q_INVOKABLE static void copy(const QString &text);
    Q_INVOKABLE void powerOff();
    /// What has changed after this version, or everything without one. Maps
    /// with `version`, `title` and `points`, the newest first.
    Q_INVOKABLE static QVariantList news(const QString &since);
    static QVariantList news(const QString &text, const QString &since);
    /// Who is logged in.
    Q_PROPERTY(QString user READ user CONSTANT)
    /// The file with the picture behind the lock.
    Q_PROPERTY(QString lockPicture READ lockPicture CONSTANT)
    static QString user();
    /// There is a program that keeps others out.
    Q_INVOKABLE static bool canLock();
    /// Nothing can be seen or used until the user has entered the password.
    Q_INVOKABLE void lock(const QColor &accent);
    static QString lockPicture();
    Q_INVOKABLE void reboot();
    /// Starts this program again, needed after an update.
    Q_INVOKABLE void restartShell();
    Q_INVOKABLE void quit();
    /// Shows a message over other programs.
    Q_INVOKABLE void notify(const QString &title, const QString &text, bool important = true);
    /// One about a picture with buttons, a name and a label for each. The
    /// answer is `chosen`, tapping on the message counts as the first one.
    Q_INVOKABLE void offer(const QString &title, const QString &text, const QString &picture, const QStringList &actions);

Q_SIGNALS:
    void inputChanged();
    void failed(const QString &message);
    void heldChanged();
    /// The deck is about to switch off or to start again.
    void goingDown();
    /// What the user did with a message of `offer`.
    void chosen(const QString &action, const QString &picture);
    /// `how` is `off` or `restart`.
    void heldBack(const QString &how);

private:
    explicit Session(QObject *parent);
    Q_SLOT void actionInvoked(uint id, const QString &action);
    void askLogind(const QString &method);

    uint m_notification = 0;
    /// The pictures the last messages were about.
    QHash<uint, QString> m_offers;
    QString m_first;
    bool m_held = false;
};
