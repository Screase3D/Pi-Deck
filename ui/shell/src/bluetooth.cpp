#include "bluetooth.h"

#include "desk.h"
#include "prefs.h"
#include "session.h"

#include <QCoreApplication>
#include <QDBusMetaType>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDBusVariant>
#include <QQmlEngine>
#include <QThreadPool>
#include <QTimer>
#include <algorithm>
#include <fcntl.h>
#include <linux/rfkill.h>
#include <unistd.h>
#include <utility>

using namespace Qt::StringLiterals;

namespace {

const auto bluez = u"org.bluez"_s;
const auto adapterInterface = u"org.bluez.Adapter1"_s;
const auto deviceInterface = u"org.bluez.Device1"_s;
const auto batteryInterface = u"org.bluez.Battery1"_s;
const auto properties = u"org.freedesktop.DBus.Properties"_s;
const auto objectManager = u"org.freedesktop.DBus.ObjectManager"_s;
const auto agentPath = u"/io/github/screase3d/PiDeck/Pairing"_s;
constexpr int usual = 10'000;
/// Somebody may have to type a code first.
constexpr int long_ = 70'000;

/// The adapter can be blocked by a switch of the kernel, then BlueZ is not
/// allowed to turn it on. Whoever sits at the deck may change that. systemd
/// remembers the switch, BlueZ itself turns every adapter on with each start.
void block(bool blocked)
{
    const int file = ::open("/dev/rfkill", O_WRONLY | O_CLOEXEC);
    if (file < 0) {
        return;
    }
    rfkill_event event = {};
    event.type = RFKILL_TYPE_BLUETOOTH;
    event.op = RFKILL_OP_CHANGE_ALL;
    event.soft = blocked;
    [[maybe_unused]] const auto written = ::write(file, &event, RFKILL_EVENT_SIZE_V1);
    ::close(file);
}

QString kindOf(const QVariantMap &device)
{
    const auto icon = device.value(u"Icon"_s).toString();
    if (icon == "input-gaming"_L1) {
        return u"game"_s;
    }
    if (icon == "input-keyboard"_L1) {
        return u"keyboard"_s;
    }
    if (icon == "input-mouse"_L1 || icon == "input-tablet"_L1) {
        return u"mouse"_s;
    }
    if (icon == "audio-card"_L1 || icon == "audio-speakers"_L1) {
        return u"sound"_s;
    }
    if (icon.startsWith("audio"_L1)) {
        return u"headphones"_s;
    }
    return icon == "phone"_L1 ? u"phone"_s : u"bluetooth"_s;
}

} // namespace

Bluetooth *Bluetooth::create(QQmlEngine *, QJSEngine *)
{
    static auto *bluetooth = new Bluetooth(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(bluetooth, QJSEngine::CppOwnership);
    return bluetooth;
}

Bluetooth::Bluetooth(QObject *parent)
    : QObject(parent)
    , m_bus(QDBusConnection::systemBus())
{
    m_soon.setSingleShot(true);
    m_soon.setInterval(200);
    connect(&m_soon, &QTimer::timeout, this, &Bluetooth::look);
    if (Session::isSimulated()) {
        m_adapter = u"/org/bluez/hci0"_s;
        m_on = true;
        const auto one = [this](const QString &name, const QString &kind, bool known, bool connected, int battery) {
            m_devices << QVariantMap{{u"path"_s, name}, {u"name"_s, name}, {u"kind"_s, kind}, {u"known"_s, known},
                                     {u"connected"_s, connected}, {u"busy"_s, false}, {u"battery"_s, battery},
                                     {u"strength"_s, -60}};
        };
        one(u"Controller"_s, u"game"_s, true, true, 80);
        one(u"Headphones"_s, u"headphones"_s, true, false, -1);
        one(u"Keyboard"_s, u"keyboard"_s, false, false, -1);
        return;
    }
    qDBusRegisterMetaType<Sections>();
    qDBusRegisterMetaType<ManagedObjects>();
    m_bus.connect(bluez, u"/"_s, objectManager, u"InterfacesAdded"_s, &m_soon, SLOT(start()));
    m_bus.connect(bluez, u"/"_s, objectManager, u"InterfacesRemoved"_s, &m_soon, SLOT(start()));
    // From every device, their paths are not known yet.
    m_bus.connect(bluez, QString(), properties, u"PropertiesChanged"_s, &m_soon, SLOT(start()));
    look();
}

void Bluetooth::call(const QString &path, const QString &interface, const QString &method,
                     const QVariantList &arguments, int patience, Answer answer, Answer refusal)
{
    auto message = QDBusMessage::createMethodCall(bluez, path, interface, method);
    message.setArguments(arguments);
    message.setAutoStartService(false);
    auto *watcher = new QDBusPendingCallWatcher(m_bus.asyncCall(message, patience), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this,
            [watcher, answer = std::move(answer), refusal = std::move(refusal)] {
                watcher->deleteLater();
                const auto &then = watcher->isError() ? refusal : answer;
                if (then) {
                    then(watcher->reply());
                }
            });
}

void Bluetooth::set(const QString &path, const QString &interface, const QString &property, const QVariant &value,
                    Answer answer, Answer refusal)
{
    call(path, properties, u"Set"_s, {interface, property, QVariant::fromValue(QDBusVariant(value))}, usual,
         std::move(answer), std::move(refusal));
}

void Bluetooth::look()
{
    call(u"/"_s, objectManager, u"GetManagedObjects"_s, {}, usual,
         [this](const QDBusMessage &reply) {
             show(qdbus_cast<ManagedObjects>(reply.arguments().value(0).value<QDBusArgument>()));
         },
         [this](const QDBusMessage &) { show({}); });
}

void Bluetooth::show(const ManagedObjects &objects)
{
    const bool fresh = m_adapter.isEmpty();
    m_adapter.clear();
    m_on = m_searching = false;
    m_devices.clear();
    for (auto it = objects.cbegin(); it != objects.cend(); ++it) {
        if (const auto adapter = it->value(adapterInterface); !adapter.isEmpty() && m_adapter.isEmpty()) {
            m_adapter = it.key().path();
            m_on = adapter.value(u"Powered"_s).toBool();
            m_searching = adapter.value(u"Discovering"_s).toBool();
        }
        const auto device = it->value(deviceInterface);
        const bool known = device.value(u"Paired"_s).toBool();
        // Without a name it is most likely the television of a neighbour.
        if (device.isEmpty() || (!known && !device.contains(u"Name"_s))) {
            continue;
        }
        const auto battery = it->value(batteryInterface).value(u"Percentage"_s);
        m_devices << QVariantMap{
            {u"path"_s, it.key().path()},
            {u"name"_s, device.value(u"Alias"_s)},
            {u"kind"_s, kindOf(device)},
            {u"known"_s, known},
            {u"connected"_s, device.value(u"Connected"_s).toBool()},
            {u"busy"_s, m_busy.contains(it.key().path())},
            {u"battery"_s, battery.isValid() ? battery.toInt() : -1},
            {u"strength"_s, device.value(u"RSSI"_s, -100).toInt()},
        };
    }
    std::ranges::stable_sort(m_devices, [](const QVariant &a, const QVariant &b) {
        const auto x = a.toMap();
        const auto y = b.toMap();
        const auto rank = [](const QVariantMap &d) {
            return d.value(u"connected"_s).toBool() ? 0 : d.value(u"known"_s).toBool() ? 1 : 2;
        };
        return rank(x) != rank(y) ? rank(x) < rank(y)
                                  : x.value(u"name"_s).toString().localeAwareCompare(y.value(u"name"_s).toString()) < 0;
    });
    if (m_adapter.isEmpty()) {
        m_agent = false;
    } else {
        registerAgent();
    }
    if (fresh && m_on && Prefs::create(nullptr, nullptr)->property("bluetoothOff").toBool()) {
        m_on = false;
        turn(false);
    }
    Q_EMIT changed();
    compare();
}

void Bluetooth::compare()
{
    QHash<QString, QVariantMap> here;
    for (const auto &one : std::as_const(m_devices)) {
        const auto device = one.toMap();
        const auto path = device.value(u"path"_s).toString();
        if (!device.value(u"connected"_s).toBool() || !device.value(u"known"_s).toBool()) {
            continue;
        }
        here.insert(path, device);
        const int battery = device.value(u"battery"_s).toInt();
        if (battery > 25) {
            m_weak.removeAll(path);
        } else if (battery >= 0 && battery <= 12 && !m_weak.contains(path)) {
            m_weak << path;
            Q_EMIT weak(device);
        }
    }
    // What is there at the start is no news.
    if (const auto before = std::exchange(m_here, here)) {
        for (const auto &device : std::as_const(here)) {
            if (!before->contains(device.value(u"path"_s).toString())) {
                Q_EMIT arrived(device);
            }
        }
        for (const auto &device : *before) {
            if (!here.contains(device.value(u"path"_s).toString())) {
                Q_EMIT left(device);
            }
        }
    }
}

void Bluetooth::registerAgent()
{
    if (std::exchange(m_agent, true)) {
        return;
    }
    static auto *agent = new PairingAgent(this);
    m_bus.registerObject(agentPath, agent, QDBusConnection::ExportScriptableSlots);
    const auto manager = u"org.bluez.AgentManager1"_s;
    const auto path = QVariant::fromValue(QDBusObjectPath(agentPath));
    call(u"/org/bluez"_s, manager, u"RegisterAgent"_s, {path, u"KeyboardDisplay"_s}, usual,
         [this, manager, path](const QDBusMessage &) {
             // On a desktop its own tool answers when a phone knocks.
             if (Desk::isAlone()) {
                 call(u"/org/bluez"_s, manager, u"RequestDefaultAgent"_s, {path}, usual);
             }
         });
}

void Bluetooth::setOn(bool on)
{
    m_on = on;
    Q_EMIT changed();
    if (Session::isSimulated()) {
        return;
    }
    // Not every adapter is one systemd recognises again.
    Prefs::create(nullptr, nullptr)->setProperty("bluetoothOff", !on);
    turn(on);
}

void Bluetooth::turn(bool on)
{
    if (m_adapter.isEmpty()) {
        return;
    }
    if (!on) {
        const auto done = [this](const QDBusMessage &) {
            QThreadPool::globalInstance()->start([] { block(true); });
            look();
        };
        set(m_adapter, adapterInterface, u"Powered"_s, false, done, done);
        return;
    }
    QThreadPool::globalInstance()->start([this] {
        block(false);
        QMetaObject::invokeMethod(this, [this] { powerUp(8); });
    });
}

/// BlueZ hears a moment later that it is allowed again.
void Bluetooth::powerUp(int tries)
{
    set(m_adapter, adapterInterface, u"Powered"_s, true, {}, [this, tries](const QDBusMessage &) {
        if (tries > 1 && m_on) {
            QTimer::singleShot(250, this, [this, tries] { powerUp(tries - 1); });
        } else {
            look();
        }
    });
}

void Bluetooth::setSearching(bool searching)
{
    if (searching == m_searching || m_adapter.isEmpty()) {
        return;
    }
    m_searching = searching;
    Q_EMIT changed();
    if (!Session::isSimulated()) {
        call(m_adapter, adapterInterface, searching ? u"StartDiscovery"_s : u"StopDiscovery"_s, {}, usual, {},
             [this](const QDBusMessage &) { m_soon.start(); });
    }
}

QString Bluetooth::nameOf(const QString &path) const
{
    for (const auto &one : m_devices) {
        if (const auto device = one.toMap(); device.value(u"path"_s) == path) {
            return device.value(u"name"_s).toString();
        }
    }
    return path.section(u'/', -1);
}

void Bluetooth::connectTo(const QString &path)
{
    if (Session::isSimulated() || m_busy.contains(path)) {
        return;
    }
    m_busy << path;
    m_soon.start();
    const auto known = std::ranges::any_of(m_devices, [&path](const QVariant &one) {
        const auto device = one.toMap();
        return device.value(u"path"_s) == path && device.value(u"known"_s).toBool();
    });
    if (known) {
        reach(path, true);
        return;
    }
    // Connecting works better while nobody is searching.
    setSearching(false);
    call(path, deviceInterface, u"Pair"_s, {}, long_,
         [this, path](const QDBusMessage &) {
             // From now on it may come back by itself.
             set(path, deviceInterface, u"Trusted"_s, true, [this, path](const QDBusMessage &) { reach(path, true); },
                 [this, path](const QDBusMessage &) { reach(path, true); });
         },
         [this, path](const QDBusMessage &error) {
             if (error.errorName().endsWith("AlreadyExists"_L1)) {
                 reach(path, true);
                 return;
             }
             const bool refused = error.errorName().contains("Authentication"_L1);
             finish(path, refused ? u"refused"_s : u"unreachable"_s);
         });
}

void Bluetooth::reach(const QString &path, bool again)
{
    call(path, deviceInterface, u"Connect"_s, {}, long_, [this, path](const QDBusMessage &) { finish(path, {}); },
         [this, path, again](const QDBusMessage &error) {
             if (error.errorName().endsWith("AlreadyConnected"_L1)) {
                 finish(path, {});
             } else if (again) {
                 // Controllers often need a second attempt right after pairing.
                 QTimer::singleShot(1500, this, [this, path] { reach(path, false); });
             } else {
                 finish(path, u"unreachable"_s);
             }
         });
}

void Bluetooth::finish(const QString &path, const QString &reason)
{
    m_busy.removeAll(path);
    if (m_question.value(u"path"_s) == path) {
        ask({});
    }
    m_soon.start();
    if (reason.isEmpty()) {
        Q_EMIT connected(nameOf(path));
    } else {
        Q_EMIT failed(nameOf(path), reason);
    }
}

void Bluetooth::disconnectFrom(const QString &path)
{
    if (!Session::isSimulated()) {
        call(path, deviceInterface, u"Disconnect"_s, {}, usual, [this](const QDBusMessage &) { m_soon.start(); });
    }
}

void Bluetooth::forget(const QString &path)
{
    if (!Session::isSimulated()) {
        call(m_adapter, adapterInterface, u"RemoveDevice"_s, {QVariant::fromValue(QDBusObjectPath(path))}, usual,
             [this](const QDBusMessage &) { m_soon.start(); });
    }
}

void Bluetooth::ask(const QVariantMap &question)
{
    m_question = question;
    Q_EMIT questionChanged();
}

void Bluetooth::answer(bool same)
{
    if (const auto waiting = std::exchange(m_waiting, std::nullopt)) {
        m_bus.send(same ? waiting->createReply()
                        : waiting->createErrorReply(u"org.bluez.Error.Rejected"_s, u"not the same"_s));
    } else if (!same) {
        // Only a code to type, so the attempt itself is stopped.
        call(m_question.value(u"path"_s).toString(), deviceInterface, u"CancelPairing"_s, {}, usual);
    }
    ask({});
}

// ---------------------------------------------------------------- agent

void PairingAgent::refuse()
{
    sendErrorReply(u"org.bluez.Error.Rejected"_s, u"not possible here"_s);
}

void PairingAgent::Release()
{
    m_bluetooth->m_agent = false;
}

QString PairingAgent::RequestPinCode(const QDBusObjectPath &)
{
    // Old headphones and controllers without a screen all have this one.
    return u"0000"_s;
}

void PairingAgent::DisplayPinCode(const QDBusObjectPath &device, const QString &code)
{
    m_bluetooth->ask({{u"path"_s, device.path()}, {u"name"_s, m_bluetooth->nameOf(device.path())}, {u"code"_s, code},
                      {u"confirm"_s, false}});
}

uint PairingAgent::RequestPasskey(const QDBusObjectPath &)
{
    refuse();
    return 0;
}

void PairingAgent::DisplayPasskey(const QDBusObjectPath &device, uint code, ushort)
{
    DisplayPinCode(device, QString::number(code).rightJustified(6, u'0'));
}

void PairingAgent::RequestConfirmation(const QDBusObjectPath &device, uint code)
{
    setDelayedReply(true);
    m_bluetooth->m_waiting = message();
    m_bluetooth->ask({{u"path"_s, device.path()}, {u"name"_s, m_bluetooth->nameOf(device.path())},
                      {u"code"_s, QString::number(code).rightJustified(6, u'0')}, {u"confirm"_s, true}});
}

void PairingAgent::RequestAuthorization(const QDBusObjectPath &device)
{
    // Only what the user has just chosen.
    if (!m_bluetooth->m_busy.contains(device.path())) {
        refuse();
    }
}

void PairingAgent::AuthorizeService(const QDBusObjectPath &device, const QString &)
{
    const auto known = std::ranges::any_of(m_bluetooth->m_devices, [&device](const QVariant &one) {
        const auto map = one.toMap();
        return map.value(u"path"_s) == device.path() && map.value(u"known"_s).toBool();
    });
    if (!known && !m_bluetooth->m_busy.contains(device.path())) {
        refuse();
    }
}

void PairingAgent::Cancel()
{
    m_bluetooth->m_waiting.reset();
    m_bluetooth->ask({});
}
