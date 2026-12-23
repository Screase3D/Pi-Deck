// Notices when nobody uses the deck: hides the mouse pointer and darkens the
// screen. The touch that wakes it up again does nothing else.
#pragma once

#include <QElapsedTimer>
#include <QObject>
#include <QTimer>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Idle : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Seconds without input until the deck falls asleep, 0 for never.
    Q_PROPERTY(int after READ after WRITE setAfter NOTIFY afterChanged)
    Q_PROPERTY(bool hidePointer READ hidePointer WRITE setHidePointer NOTIFY hidePointerChanged)
    Q_PROPERTY(bool asleep READ asleep NOTIFY asleepChanged)

public:
    static Idle *create(QQmlEngine *, QJSEngine *);
    int after() const { return m_after; }
    void setAfter(int seconds);
    bool hidePointer() const { return m_hidePointer; }
    void setHidePointer(bool hide);
    bool asleep() const { return m_asleep; }

Q_SIGNALS:
    void afterChanged();
    void hidePointerChanged();
    void asleepChanged();

protected:
    bool eventFilter(QObject *watched, QEvent *event) override;

    /// As if somebody had touched the screen.
    Q_INVOKABLE void wake();

private:
    explicit Idle(QObject *parent);
    void setAsleep(bool asleep);
    void showPointer(bool shown);
    void restart();

    QTimer m_sleep;
    QTimer m_pointer;
    QElapsedTimer m_awake;
    int m_after = 0;
    bool m_hidePointer = false;
    bool m_asleep = false;
    /// The rest of a gesture that woke the deck up.
    bool m_swallow = false;
    bool m_pointerHidden = false;
};
