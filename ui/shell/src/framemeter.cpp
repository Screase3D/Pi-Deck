#include "framemeter.h"

namespace {
// A longer gap means that nothing moved in between.
constexpr qint64 pauseNs = 120'000'000;
} // namespace

FrameMeter::FrameMeter(QObject *parent)
    : QObject(parent)
{
    m_clock.start();
    m_timer.setInterval(500);
    connect(&m_timer, &QTimer::timeout, this, &FrameMeter::evaluate);
}

void FrameMeter::setWindow(QQuickWindow *window)
{
    if (window == m_window) {
        return;
    }
    if (m_window) {
        disconnect(m_window, nullptr, this, nullptr);
    }
    m_window = window;
    if (window) {
        connect(window, &QQuickWindow::frameSwapped, this, &FrameMeter::onFrame, Qt::DirectConnection);
        m_timer.start();
    } else {
        m_timer.stop();
    }
    Q_EMIT windowChanged();
}

void FrameMeter::onFrame()
{
    const qint64 now = m_clock.nsecsElapsed();
    const qint64 gap = now - m_last.exchange(now);
    if (gap > pauseNs) {
        return;
    }
    ++m_frames;
    m_moving += gap;
    qint64 longest = m_gap;
    while (gap > longest && !m_gap.compare_exchange_weak(longest, gap)) { }
}

void FrameMeter::evaluate()
{
    const int frames = m_frames.exchange(0);
    const qint64 moving = m_moving.exchange(0);
    const qint64 gap = m_gap.exchange(0);
    // This text changes twice a second and causes a frame itself.
    const int rate = frames < 4 ? 0 : qRound(frames * 1e9 / qreal(moving));
    const int longest = frames < 4 ? 0 : qRound(qreal(gap) / 1e6);
    if (rate != m_rate || longest != m_longest) {
        m_rate = rate;
        m_longest = longest;
        Q_EMIT measured();
    }
}
