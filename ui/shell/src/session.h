// What the interface asks of the desktop session it runs in.
#pragma once

#include <QObject>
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
    Q_PROPERTY(bool firstStart READ firstStart CONSTANT)
    Q_PROPERTY(bool touch READ touch NOTIFY inputChanged)

public:
    static void setSimulated();
    static bool isSimulated();
    static Session *create(QQmlEngine *, QJSEngine *);

    QString version() const;
    bool simulated() const;
    bool firstStart() const { return qgetenv("PIDECK_SESSION") == "first"; }
    /// A touchscreen is connected.
    bool touch() const;

    /// The text in the clipboard. Only the program in front can read it.
    Q_INVOKABLE static QString clipboard();
    /// Puts a text into the clipboard.
    Q_INVOKABLE static void copy(const QString &text);
    Q_INVOKABLE void powerOff();
    Q_INVOKABLE void reboot();
    /// Starts this program again, needed after an update.
    Q_INVOKABLE void restartShell();
    Q_INVOKABLE void quit();
    /// Shows a message over other programs.
    Q_INVOKABLE void notify(const QString &title, const QString &text, bool important = true);

Q_SIGNALS:
    void inputChanged();
    void failed(const QString &message);

private:
    explicit Session(QObject *parent);
    void askLogind(const QString &method);

    uint m_notification = 0;
};
