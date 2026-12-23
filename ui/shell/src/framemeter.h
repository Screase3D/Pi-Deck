// Counts the frames a window really shows.
#pragma once

#include <QElapsedTimer>
#include <QPointer>
#include <QQuickWindow>
#include <QTimer>
#include <QtQml/qqmlregistration.h>
#include <atomic>

class FrameMeter : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    /// Counting costs a little, so it stops without a window.
    Q_PROPERTY(QQuickWindow *window READ window WRITE setWindow NOTIFY windowChanged)
    /// Frames per second, 0 while nothing moves.
    Q_PROPERTY(int rate READ rate NOTIFY measured)
    /// Longest gap between two frames of one movement in milliseconds.
    Q_PROPERTY(int longest READ longest NOTIFY measured)

public:
    explicit FrameMeter(QObject *parent = nullptr);
    QQuickWindow *window() const { return m_window; }
    void setWindow(QQuickWindow *window);
    int rate() const { return m_rate; }
    int longest() const { return m_longest; }

Q_SIGNALS:
    void windowChanged();
    void measured();

private:
    void onFrame();
    void evaluate();

    QPointer<QQuickWindow> m_window;
    QTimer m_timer;
    QElapsedTimer m_clock;
    // Written by the render thread.
    std::atomic<qint64> m_last = 0;
    std::atomic<qint64> m_moving = 0;
    std::atomic<qint64> m_gap = 0;
    std::atomic<int> m_frames = 0;
    int m_rate = 0;
    int m_longest = 0;
};
