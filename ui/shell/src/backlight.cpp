#include "backlight.h"

#include "prefs.h"
#include "session.h"

#include <QCoreApplication>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDir>
#include <QFile>
#include <QQmlEngine>
#include <QThreadPool>

using namespace Qt::StringLiterals;

namespace {

QDBusMessage plasma(const QString &method)
{
    return QDBusMessage::createMethodCall(u"org.kde.Solid.PowerManagement"_s,
                                          u"/org/kde/Solid/PowerManagement/Actions/BrightnessControl"_s,
                                          u"org.kde.Solid.PowerManagement.Actions.BrightnessControl"_s, method);
}

int readNumber(const QString &path)
{
    QFile file(path);
    return file.open(QIODevice::ReadOnly) ? file.readAll().trimmed().toInt() : 0;
}

} // namespace

Backlight *Backlight::create(QQmlEngine *, QJSEngine *)
{
    static auto *backlight = new Backlight(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(backlight, QJSEngine::CppOwnership);
    return backlight;
}

Backlight::Backlight(QObject *parent)
    : QObject(parent)
{
    // Monitors on HDMI need a moment for each change.
    m_send.setSingleShot(true);
    m_send.setInterval(60);
    connect(&m_send, &QTimer::timeout, this, &Backlight::send);
    refresh();
}

void Backlight::refresh()
{
    if (Session::isSimulated()) {
        if (m_maximum == 0) {
            take(80, 100);
        }
    } else if (!m_send.isActive()) {
        askPlasma();
    }
}

void Backlight::askPlasma()
{
    auto bus = QDBusConnection::sessionBus();
    auto *watcher = new QDBusPendingCallWatcher(bus.asyncCall(plasma(u"brightnessMax"_s), 2000), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher, bus] {
        watcher->deleteLater();
        const QDBusPendingReply<int> maximum = *watcher;
        if (maximum.isError() || maximum.value() <= 0) {
            askKernel();
            return;
        }
        auto *second = new QDBusPendingCallWatcher(bus.asyncCall(plasma(u"brightness"_s), 2000), this);
        connect(second, &QDBusPendingCallWatcher::finished, this, [this, second, top = maximum.value()] {
            second->deleteLater();
            const QDBusPendingReply<int> value = *second;
            if (!value.isError()) {
                m_way = Way::Plasma;
                take(value.value(), top);
            }
        });
    });
}

void Backlight::askKernel()
{
    QThreadPool::globalInstance()->start([this] {
        const QDir dir(u"/sys/class/backlight"_s);
        const auto devices = dir.entryList(QDir::Dirs | QDir::NoDotAndDotDot);
        if (devices.isEmpty()) {
            // Only our own session can change the picture.
            if (qEnvironmentVariableIsSet("PIDECK_SESSION")) {
                QMetaObject::invokeMethod(this, [this] {
                    m_way = Way::Picture;
                    take(Prefs::create(nullptr, nullptr)->property("pictureLevel").toInt(), 100);
                });
            }
            return;
        }
        const auto device = devices.first();
        const int value = readNumber(dir.filePath(device + u"/brightness"_s));
        const int maximum = readNumber(dir.filePath(device + u"/max_brightness"_s));
        QMetaObject::invokeMethod(this, [this, device, value, maximum] {
            m_device = device;
            m_way = Way::Kernel;
            take(value, maximum);
        });
    });
}

void Backlight::take(int value, int maximum)
{
    if (maximum <= 0 || m_resting || m_send.isActive()) {
        return;
    }
    m_maximum = maximum;
    m_level = qreal(value) / maximum;
    Q_EMIT changed();
}

qreal Backlight::picture() const
{
    // Even the darkest step can be read in a dark room.
    return m_way == Way::Picture ? 0.15 + 0.85 * (m_resting ? 0 : m_level) : 1;
}

void Backlight::setLevel(qreal level)
{
    // Never completely dark, or there would be no way back by touch.
    m_level = qBound(0.05, level, 1.0);
    Q_EMIT changed();
    if (!Session::isSimulated() && !m_send.isActive()) {
        m_send.start();
    }
}

void Backlight::rest(bool resting)
{
    if (resting != m_resting && available()) {
        m_resting = resting;
        Q_EMIT changed();
        if (!Session::isSimulated()) {
            m_send.start();
        }
    }
}

void Backlight::send()
{
    if (m_way == Way::Picture) {
        auto *prefs = Prefs::create(nullptr, nullptr);
        prefs->setProperty("pictureLevel", qRound(m_level * 100));
        return;
    }
    const qreal level = m_resting ? qMin(m_level, 0.05) : m_level;
    const int value = qMax(1, qRound(level * m_maximum));
    if (m_way == Way::Plasma) {
        auto message = plasma(u"setBrightnessSilent"_s);
        message << value;
        QDBusConnection::sessionBus().asyncCall(message);
    } else if (m_way == Way::Kernel) {
        auto message = QDBusMessage::createMethodCall(u"org.freedesktop.login1"_s,
                                                      u"/org/freedesktop/login1/session/auto"_s,
                                                      u"org.freedesktop.login1.Session"_s, u"SetBrightness"_s);
        message << u"backlight"_s << m_device << quint32(value);
        QDBusConnection::systemBus().asyncCall(message);
    }
}
