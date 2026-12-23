#include "idle.h"

#include <QEvent>
#include <QGuiApplication>
#include <QQmlEngine>
#include <QWindow>

Idle *Idle::create(QQmlEngine *, QJSEngine *)
{
    static auto *idle = new Idle(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(idle, QJSEngine::CppOwnership);
    return idle;
}

Idle::Idle(QObject *parent)
    : QObject(parent)
{
    m_sleep.setSingleShot(true);
    connect(&m_sleep, &QTimer::timeout, this, [this] { setAsleep(true); });
    m_pointer.setSingleShot(true);
    m_pointer.setInterval(3000);
    connect(&m_pointer, &QTimer::timeout, this, [this] { showPointer(false); });
    // Another program is in front, that one decides about the screen.
    connect(qGuiApp, &QGuiApplication::applicationStateChanged, this, [this] {
        setAsleep(false);
        restart();
    });
    qGuiApp->installEventFilter(this);
}

void Idle::setAfter(int seconds)
{
    if (seconds != m_after) {
        m_after = seconds;
        Q_EMIT afterChanged();
        restart();
    }
}

void Idle::setHidePointer(bool hide)
{
    if (hide != m_hidePointer) {
        m_hidePointer = hide;
        Q_EMIT hidePointerChanged();
        showPointer(!hide);
    }
}

void Idle::restart()
{
    if (m_after > 0 && QGuiApplication::applicationState() == Qt::ApplicationActive) {
        m_sleep.start(m_after * 1000);
    } else {
        m_sleep.stop();
    }
}

void Idle::wake()
{
    setAsleep(false);
    restart();
}

void Idle::setAsleep(bool asleep)
{
    if (asleep != m_asleep) {
        m_asleep = asleep;
        Q_EMIT asleepChanged();
    }
}

void Idle::showPointer(bool shown)
{
    if (shown != m_pointerHidden) {
        return;
    }
    m_pointerHidden = !shown;
    if (shown) {
        QGuiApplication::restoreOverrideCursor();
    } else {
        QGuiApplication::setOverrideCursor(Qt::BlankCursor);
    }
}

bool Idle::eventFilter(QObject *watched, QEvent *event)
{
    // Windows get every event first, the items in them see it later again.
    if (!watched->isWindowType()) {
        return false;
    }
    bool begins = false;
    switch (event->type()) {
    case QEvent::MouseMove:
        showPointer(true);
        if (m_hidePointer) {
            m_pointer.start();
        }
        break;
    case QEvent::TouchBegin:
        if (m_hidePointer) {
            showPointer(false);
        }
        begins = true;
        break;
    case QEvent::KeyPress:
    case QEvent::MouseButtonPress:
    case QEvent::Wheel:
        begins = true;
        break;
    case QEvent::TouchUpdate:
        break;
    case QEvent::KeyRelease:
    case QEvent::MouseButtonRelease:
    case QEvent::TouchEnd:
    case QEvent::TouchCancel: {
        const bool swallowed = m_swallow;
        m_swallow = false;
        restart();
        return swallowed;
    }
    default:
        return false;
    }
    restart();
    const bool wakes = m_asleep;
    if (wakes) {
        m_awake.start();
        setAsleep(false);
    }
    // Some screens move the pointer before they press.
    if (begins && (wakes || (m_awake.isValid() && m_awake.elapsed() < 300))) {
        m_swallow = event->type() != QEvent::Wheel;
        return true;
    }
    return wakes || m_swallow;
}
