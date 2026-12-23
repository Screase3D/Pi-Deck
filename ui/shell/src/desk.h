// The session around the interface. In a session of its own Pi-Deck is the
// whole user interface: a helper at its side tells about the windows of other
// programs, shows a handle to come back and asks for passwords.
#pragma once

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
    /// Maps with `id`, `app`, `title`, `active` and `program`, the last used
    /// one first.
    Q_PROPERTY(QVariantList windows READ windows NOTIFY windowsChanged)
    /// `id`, `message`, `user` and `again` while somebody needs a password.
    Q_PROPERTY(QVariantMap question READ question NOTIFY questionChanged)
    /// The handle at the edge that leads back from other programs, see `Grip`
    /// in crates/pideck-session/src/link.rs.
    Q_PROPERTY(QVariantMap grip READ grip WRITE setGrip NOTIFY gripChanged)
    /// The handle turns red.
    Q_PROPERTY(bool alarm READ alarm WRITE setAlarm NOTIFY alarmChanged)

public:
    static Desk *create(QQmlEngine *, QJSEngine *);
    ~Desk() override;
    static bool isAlone();
    bool alone() const { return isAlone(); }
    QVariantList windows() const { return m_windows; }
    QVariantMap question() const { return m_question; }
    QVariantMap grip() const { return m_grip; }
    void setGrip(const QVariantMap &grip);
    bool alarm() const { return m_alarm; }
    void setAlarm(bool alarm);

    Q_INVOKABLE void activate(int window);
    /// Brings the window of a program back that is already open.
    Q_INVOKABLE bool resume(const QString &program);
    Q_INVOKABLE void close(int window);
    /// The next new window belongs to this program.
    Q_INVOKABLE void expect(const QString &program);
    Q_INVOKABLE void answer(const QString &password);
    Q_INVOKABLE void refuse();
    /// Ends the session, back to the login screen.
    Q_INVOKABLE void logOut();
    /// The next input switches it on again.
    Q_INVOKABLE void screenOff();
    /// Back to the program that was in front before Pi-Deck came up by itself.
    Q_INVOKABLE void goBack();
    /// Forgets that program.
    Q_INVOKABLE void stay();

public Q_SLOTS:
    /// Called over D-Bus by the key that leads home.
    Q_SCRIPTABLE void Home();
    /// The power button.
    Q_SCRIPTABLE void Power();

Q_SIGNALS:
    void windowsChanged();
    void questionChanged();
    void gripChanged();
    void alarmChanged();
    /// The key was pressed while the interface was already in front.
    void homePressed();
    void powerPressed();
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
    void takeWindows(const QJsonArray &windows);

    QProcess m_helper;
    QByteArray m_buffer;
    QTimer m_again;
    QVariantList m_windows;
    QVariantMap m_question;
    QHash<int, QString> m_programs;
    QString m_expected;
    QTimer m_patience;
    bool m_front = true;
    /// The window Pi-Deck has interrupted.
    int m_interrupted = 0;
    QVariantMap m_grip;
    bool m_alarm = false;
};
