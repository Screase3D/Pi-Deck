#include "controllers.h"

#include "session.h"

#include <QCoreApplication>
#include <QDir>
#include <QGuiApplication>
#include <QKeyEvent>
#include <QQmlEngine>
#include <QWindow>
#include <algorithm>
#include <cerrno>
#include <fcntl.h>
#include <sys/ioctl.h>
#include <unistd.h>

using namespace Qt::StringLiterals;

namespace {

const auto directory = u"/dev/input"_s;
/// See NAME in crates/pideck-session/src/pad.rs.
const auto ours = "Pi-Deck touch buttons"_L1;
/// See NAME in crates/pideck-session/src/gamepad.rs.
const auto mapped = "Pi-Deck controller"_L1;
constexpr int sony = 0x054c;
constexpr int nintendo = 0x057e;
constexpr int firstRepeat = 420;
constexpr int nextRepeat = 110;

int keyFor(quint16 button, bool swapped)
{
    switch (button) {
    case BTN_SOUTH:
        return swapped ? Qt::Key_Escape : Qt::Key_Return;
    case BTN_EAST:
        return swapped ? Qt::Key_Return : Qt::Key_Escape;
    case BTN_NORTH:
        return Qt::Key_Space;
    case BTN_WEST:
        return Qt::Key_F;
    case BTN_TL:
        return Qt::Key_Backtab;
    case BTN_TR:
        return Qt::Key_Tab;
    case BTN_START:
        return Qt::Key_M;
    case BTN_DPAD_UP:
        return Qt::Key_Up;
    case BTN_DPAD_DOWN:
        return Qt::Key_Down;
    case BTN_DPAD_LEFT:
        return Qt::Key_Left;
    case BTN_DPAD_RIGHT:
        return Qt::Key_Right;
    default:
        return 0;
    }
}

bool hasBit(const unsigned char *bits, int bit)
{
    return bits[bit / 8] & (1 << (bit % 8));
}

} // namespace

Controllers *Controllers::instance()
{
    static auto *controllers = new Controllers(QCoreApplication::instance());
    return controllers;
}

Controllers *Controllers::create(QQmlEngine *, QJSEngine *)
{
    QJSEngine::setObjectOwnership(instance(), QJSEngine::CppOwnership);
    return instance();
}

Controllers::Controllers(QObject *parent)
    : QObject(parent)
{
    connect(&m_repeat, &QTimer::timeout, this, [this] {
        m_repeat.setInterval(nextRepeat);
        press(m_held, true, true);
    });
    if (Session::isSimulated()) {
        m_buttons = {u"south"_s, u"right"_s};
        m_sticks[0] = 0.6;
        m_sticks[1] = -0.5;
        m_pull[1] = 0.7;
        return;
    }
    // The rights come a moment after the file.
    m_soon.setSingleShot(true);
    m_soon.setInterval(700);
    connect(&m_soon, &QTimer::timeout, this, &Controllers::look);
    connect(&m_watcher, &QFileSystemWatcher::directoryChanged, &m_soon, qOverload<>(&QTimer::start));
    m_watcher.addPath(directory);
    look();
}

Controllers::~Controllers()
{
    for (const auto &device : std::as_const(m_devices)) {
        ::close(device->file);
    }
}

QStringList Controllers::names() const
{
    QStringList names;
    for (const auto &device : m_devices) {
        if (!device->hidden) {
            names << device->name;
        }
    }
    names.sort();
    return names;
}

QVariantList Controllers::devices() const
{
    if (Session::isSimulated()) {
        return {QVariantMap{{u"name"_s, u"Simulated Controller"_s}, {u"family"_s, u"xbox"_s}}};
    }
    QVariantList all;
    for (const auto &device : m_devices) {
        if (!device->hidden) {
            all << QVariantMap{{u"name"_s, device->name}, {u"family"_s, device->shape.family}};
        }
    }
    return all;
}

Controllers::Shape Controllers::shapeOf(int vendor, const QSet<int> &axes)
{
    // The same rules as in crates/pideck-session/src/gamepad.rs.
    Shape shape;
    shape.trueNames = vendor == sony || vendor == nintendo;
    shape.family = vendor == sony ? u"playstation"_s : vendor == nintendo ? u"nintendo"_s : u"xbox"_s;
    const bool own = axes.contains(ABS_RX);
    if (axes.contains(ABS_GAS) && axes.contains(ABS_BRAKE)) {
        // An Xbox controller over Bluetooth.
        shape.triggerL = ABS_BRAKE;
        shape.triggerR = ABS_GAS;
    } else if (!own || !axes.contains(ABS_Z)) {
        shape.triggerL = shape.triggerR = -1;
    }
    if (!own) {
        shape.rightX = ABS_Z;
        shape.rightY = ABS_RZ;
    }
    return shape;
}

QString Controllers::place(const Shape &shape, quint16 code)
{
    switch (code) {
    case BTN_SOUTH: return u"south"_s;
    case BTN_EAST: return u"east"_s;
    case BTN_NORTH: return shape.trueNames ? u"north"_s : u"west"_s;
    case BTN_WEST: return shape.trueNames ? u"west"_s : u"north"_s;
    case BTN_TL: return u"l1"_s;
    case BTN_TR: return u"r1"_s;
    case BTN_TL2: return shape.triggerL < 0 ? u"l2"_s : QString();
    case BTN_TR2: return shape.triggerR < 0 ? u"r2"_s : QString();
    case BTN_THUMBL: return u"l3"_s;
    case BTN_THUMBR: return u"r3"_s;
    case BTN_SELECT: return u"select"_s;
    case BTN_START: return u"start"_s;
    case BTN_MODE: return u"guide"_s;
    case BTN_DPAD_UP: return u"up"_s;
    case BTN_DPAD_DOWN: return u"down"_s;
    case BTN_DPAD_LEFT: return u"left"_s;
    case BTN_DPAD_RIGHT: return u"right"_s;
    }
    return {};
}

QVariantMap Controllers::hands() const
{
    const auto stick = [this](int at) { return QVariantMap{{u"x"_s, m_sticks[at]}, {u"y"_s, m_sticks[at + 1]}}; };
    return {{u"buttons"_s, m_buttons},
            {u"left"_s, stick(0)},
            {u"right"_s, stick(2)},
            {u"pull"_s, QVariantList{m_pull[0], m_pull[1]}}};
}

void Controllers::setWatching(bool watching)
{
    if (watching != m_watching) {
        m_watching = watching;
        if (!Session::isSimulated()) {
            m_buttons.clear();
            std::ranges::fill(m_sticks, 0);
            std::ranges::fill(m_pull, 0);
        }
        Q_EMIT handsChanged();
    }
}

void Controllers::observe(const Shape &shape, quint16 type, quint16 code, qint32 value, qint32 least, qint32 most)
{
    if (!m_watching) {
        return;
    }
    const auto before = m_buttons;
    const auto hold = [this](const QString &name, bool down) {
        if (!down) {
            m_buttons.removeAll(name);
        } else if (!m_buttons.contains(name)) {
            m_buttons << name;
        }
    };
    if (type == EV_KEY) {
        const auto name = place(shape, code);
        if (name.isEmpty() || value == 2) {
            return;
        }
        hold(name, value == 1);
    } else if (type == EV_ABS && most > least) {
        const double share = (value - least) / (double(most) - least);
        const double way = 2 * share - 1;
        if (code == ABS_HAT0X) {
            hold(u"left"_s, way < -0.5);
            hold(u"right"_s, way > 0.5);
        } else if (code == ABS_HAT0Y) {
            hold(u"up"_s, way < -0.5);
            hold(u"down"_s, way > 0.5);
        } else if (code == shape.triggerL || code == shape.triggerR) {
            const int at = code == shape.triggerL ? 0 : 1;
            m_pull[at] = share;
            const auto name = at == 0 ? u"l2"_s : u"r2"_s;
            hold(name, share > (m_buttons.contains(name) ? 0.28 : 0.4));
        } else if (const int at = code == ABS_X ? 0 : code == ABS_Y ? 1 : code == shape.rightX ? 2 : code == shape.rightY ? 3 : -1; at >= 0) {
            m_sticks[at] = way;
        } else {
            return;
        }
    } else {
        return;
    }
    Q_EMIT handsChanged();
    for (const auto &name : std::as_const(m_buttons)) {
        if (!before.contains(name)) {
            Q_EMIT pressed(name);
        }
    }
}

void Controllers::look()
{
    const auto files = QDir(directory).entryList({u"event*"_s}, QDir::System);
    bool changed = false;
    for (const auto &name : files) {
        const auto path = directory + u'/' + name;
        if (m_devices.contains(path)) {
            continue;
        }
        const int file = ::open(QFile::encodeName(path).constData(), O_RDONLY | O_NONBLOCK | O_CLOEXEC);
        if (file < 0) {
            continue;
        }
        unsigned char keys[KEY_MAX / 8 + 1] = {};
        char title[128] = {};
        ::ioctl(file, EVIOCGBIT(EV_KEY, sizeof(keys)), keys);
        ::ioctl(file, EVIOCGNAME(sizeof(title) - 1), title);
        // Touchpads and motion sensors of a controller are devices of their own.
        if (!hasBit(keys, BTN_SOUTH) || !hasBit(keys, BTN_EAST) || QLatin1StringView(title) == ours) {
            ::close(file);
            continue;
        }
        auto device = std::make_shared<Device>();
        device->name = QString::fromUtf8(title);
        device->file = file;
        device->hidden = QLatin1StringView(title) == mapped;
        unsigned char bits[ABS_MAX / 8 + 1] = {};
        ::ioctl(file, EVIOCGBIT(EV_ABS, sizeof(bits)), bits);
        QSet<int> axes;
        for (int axis = ABS_X; axis <= ABS_HAT0Y; ++axis) {
            input_absinfo info = {};
            if (hasBit(bits, axis) && ::ioctl(file, EVIOCGABS(axis), &info) == 0) {
                device->axes.insert(axis, info);
                axes << axis;
            }
        }
        input_id id = {};
        ::ioctl(file, EVIOCGID, &id);
        device->shape = shapeOf(id.vendor, axes);
        device->notifier = std::make_unique<QSocketNotifier>(file, QSocketNotifier::Read);
        connect(device->notifier.get(), &QSocketNotifier::activated, this, [this, path] { read(path); });
        m_devices.insert(path, device);
        changed = true;
    }
    if (changed) {
        Q_EMIT namesChanged();
    }
}

void Controllers::drop(const QString &path)
{
    if (const auto device = m_devices.take(path)) {
        device->notifier->setEnabled(false);
        // Not while it still calls us.
        device->notifier.release()->deleteLater();
        ::close(device->file);
        m_repeat.stop();
        Q_EMIT namesChanged();
    }
}

void Controllers::read(const QString &path)
{
    const auto device = m_devices.value(path);
    if (!device) {
        return;
    }
    input_event events[32];
    while (true) {
        const auto got = ::read(device->file, events, sizeof(events));
        if (got < 0) {
            if (errno == ENODEV) {
                drop(path);
            }
            return;
        }
        for (size_t i = 0; i < size_t(got) / sizeof(input_event); ++i) {
            const auto &event = events[i];
            const auto range = device->axes.value(event.code);
            if (device->hidden) {
                if (event.type == EV_KEY || event.type == EV_ABS) {
                    Q_EMIT used();
                }
                continue;
            }
            feed(event.type, event.code, event.value, range.minimum, range.maximum);
            observe(device->shape, event.type, event.code, event.value, range.minimum, range.maximum);
        }
        if (size_t(got) < sizeof(events)) {
            return;
        }
    }
}

void Controllers::feed(quint16 type, quint16 code, qint32 value, qint32 least, qint32 most)
{
    if (type == EV_KEY) {
        Q_EMIT used();
        if (code == BTN_MODE) {
            if (value == 1) {
                Q_EMIT homePressed();
            }
        } else if (const int key = keyFor(code, m_swapped); key != 0 && value != 2) {
            press(key, value == 1);
        }
        return;
    }
    if (type != EV_ABS || (code != ABS_X && code != ABS_Y && code != ABS_HAT0X && code != ABS_HAT0Y) || most <= least) {
        return;
    }
    // -1 to 1, whatever the device calls it.
    const double place = 2.0 * (value - least) / (double(most) - least) - 1.0;
    const int axis = code == ABS_X || code == ABS_HAT0X ? 0 : 1;
    // Lets go later than it takes hold, so that it does not flutter.
    const double edge = m_directions[axis] == 0 ? 0.6 : 0.4;
    const int direction = place > edge ? 1 : place < -edge ? -1 : 0;
    if (direction != m_directions[axis]) {
        Q_EMIT used();
        steer(axis, direction);
    }
}

void Controllers::steer(int axis, int direction)
{
    const auto key = [axis](int d) {
        return axis == 0 ? (d > 0 ? Qt::Key_Right : Qt::Key_Left) : (d > 0 ? Qt::Key_Down : Qt::Key_Up);
    };
    if (m_directions[axis] != 0) {
        press(key(m_directions[axis]), false);
    }
    m_directions[axis] = direction;
    if (direction != 0) {
        press(key(direction), true);
    }
}

void Controllers::press(int key, bool down, bool again)
{
    if (!down && key == m_held) {
        m_repeat.stop();
        m_held = 0;
    }
    auto *window = QGuiApplication::focusWindow();
    if (!m_steering || !window) {
        return;
    }
    const bool arrow = key == Qt::Key_Up || key == Qt::Key_Down || key == Qt::Key_Left || key == Qt::Key_Right;
    if (down && !again && arrow) {
        m_held = key;
        m_repeat.start(firstRepeat);
    }
    const auto modifiers = key == Qt::Key_Backtab ? Qt::ShiftModifier : Qt::NoModifier;
    QCoreApplication::postEvent(window, new QKeyEvent(down ? QEvent::KeyPress : QEvent::KeyRelease, key, modifiers,
                                                      QString(), again));
}

void Controllers::setSteering(bool steering)
{
    if (steering != m_steering) {
        m_steering = steering;
        m_repeat.stop();
        Q_EMIT steeringChanged();
    }
}
