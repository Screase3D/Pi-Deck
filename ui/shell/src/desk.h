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
    /// A handle at the edge leads back from other programs.
    Q_PROPERTY(bool handle READ handle WRITE setHandle NOTIFY handleChanged)
    /// The handle turns red.
    Q_PROPERTY(bool alarm READ alarm WRITE setAlarm NOTIFY alarmChanged)

public:
    static Desk *create(QQmlEngine *, QJSEngine *);
    ~Desk() override;
    static bool isAlone();
    bool alone() const { return isAlone(); }
    QVariantList windows() const { return m_windows; }
    QVariantMap question() const { return m_question; }
    bool handle() const { return m_handle; }
    void setHandle(bool wanted);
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

public Q_SLOTS:
    /// Called over D-Bus by the key that leads home.
    Q_SCRIPTABLE void Home();

Q_SIGNALS:
    void windowsChanged();
    void questionChanged();
    void handleChanged();
    void alarmChanged();
    /// The key was pressed while the interface was already in front.
    void homePressed();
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
    /// The window a question has interrupted.
    int m_interrupted = 0;
    bool m_handle = true;
    bool m_alarm = false;
};
