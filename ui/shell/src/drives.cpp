#include "drives.h"

#include "session.h"

#include <QCoreApplication>
#include <QDBusArgument>
#include <QDBusMetaType>
#include <QDBusPendingCallWatcher>
#include <QQmlEngine>
#include <algorithm>
#include <utility>

using namespace Qt::StringLiterals;

namespace {

const auto udisks = u"org.freedesktop.UDisks2"_s;
const auto root = u"/org/freedesktop/UDisks2"_s;
const auto objectManager = u"org.freedesktop.DBus.ObjectManager"_s;
const auto blockInterface = u"org.freedesktop.UDisks2.Block"_s;
const auto fileSystem = u"org.freedesktop.UDisks2.Filesystem"_s;
const auto driveInterface = u"org.freedesktop.UDisks2.Drive"_s;
/// Writing back what is still in the memory can take a while.
constexpr int patience = 120'000;

QString mountPoint(const QVariantMap &system)
{
    const auto points = qdbus_cast<QList<QByteArray>>(system.value(u"MountPoints"_s));
    if (points.isEmpty()) {
        return {};
    }
    // They end with a zero.
    return QString::fromUtf8(points.first().constData());
}

} // namespace

Drives *Drives::create(QQmlEngine *, QJSEngine *)
{
    static auto *drives = new Drives(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(drives, QJSEngine::CppOwnership);
    return drives;
}

Drives::Drives(QObject *parent)
    : QObject(parent)
    , m_bus(QDBusConnection::systemBus())
{
    qDBusRegisterMetaType<Sections>();
    qDBusRegisterMetaType<ManagedObjects>();
    qDBusRegisterMetaType<QList<QByteArray>>();
    m_soon.setSingleShot(true);
    m_soon.setInterval(400);
    connect(&m_soon, &QTimer::timeout, this, &Drives::look);
    if (Session::isSimulated()) {
        m_list = {QVariantMap{{u"id"_s, u"stick"_s}, {u"name"_s, u"STICK"_s}, {u"path"_s, QString()},
                              {u"size"_s, 32e9}, {u"kind"_s, u"usb"_s}, {u"busy"_s, false}}};
        return;
    }
    m_bus.connect(udisks, root, objectManager, u"InterfacesAdded"_s, &m_soon, SLOT(start()));
    m_bus.connect(udisks, root, objectManager, u"InterfacesRemoved"_s, &m_soon, SLOT(start()));
    m_bus.connect(udisks, QString(), u"org.freedesktop.DBus.Properties"_s, u"PropertiesChanged"_s, &m_soon,
                  SLOT(start()));
    look();
}

void Drives::call(const QString &path, const QString &interface, const QString &method, Answer answer, Answer refusal)
{
    auto message = QDBusMessage::createMethodCall(udisks, path, interface, method);
    if (interface != objectManager) {
        message << QVariantMap();
        message.setInteractiveAuthorizationAllowed(true);
    }
    auto *watcher = new QDBusPendingCallWatcher(m_bus.asyncCall(message, patience), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this,
            [watcher, answer = std::move(answer), refusal = std::move(refusal)] {
                watcher->deleteLater();
                (watcher->isError() ? refusal : answer)(watcher->reply());
            });
}

QVariantList Drives::pick(const ManagedObjects &objects)
{
    QVariantList list;
    for (auto it = objects.cbegin(); it != objects.cend(); ++it) {
        const auto block = it->value(blockInterface);
        if (!it->contains(fileSystem) || block.value(u"HintIgnore"_s).toBool() || block.value(u"HintSystem"_s).toBool()) {
            continue;
        }
        const auto drivePath = block.value(u"Drive"_s).value<QDBusObjectPath>().path();
        const auto drive = objects.value(QDBusObjectPath(drivePath)).value(driveInterface);
        const auto size = block.value(u"Size"_s).toULongLong();
        auto name = block.value(u"IdLabel"_s).toString();
        if (name.isEmpty()) {
            name = u"%1 %2"_s.arg(drive.value(u"Vendor"_s).toString(), drive.value(u"Model"_s).toString()).trimmed();
        }
        if (name.isEmpty()) {
            name = it.key().path().section(u'/', -1);
        }
        const auto media = drive.value(u"MediaCompatibility"_s).toStringList();
        const bool card = std::ranges::any_of(media, [](const QString &m) { return m.startsWith("flash"_L1); });
        list << QVariantMap{
            {u"id"_s, it.key().path()},
            {u"name"_s, name},
            {u"path"_s, mountPoint(it->value(fileSystem))},
            {u"size"_s, qreal(size)},
            {u"kind"_s, card ? u"card"_s : drive.value(u"ConnectionBus"_s) == u"usb"_s ? u"usb"_s : u"disk"_s},
            {u"drive"_s, drivePath},
            {u"power"_s, drive.value(u"CanPowerOff"_s).toBool()},
        };
    }
    return list;
}

void Drives::look()
{
    call(
        root, objectManager, u"GetManagedObjects"_s,
        [this](const QDBusMessage &reply) {
            auto list = pick(qdbus_cast<ManagedObjects>(reply.arguments().value(0).value<QDBusArgument>()));
            QSet<QString> now;
            for (auto &one : list) {
                auto map = one.toMap();
                const auto id = map.value(u"id"_s).toString();
                now << id;
                map.insert(u"busy"_s, m_busy.contains(id));
                one = map;
            }
            const auto fresh = now - m_known;
            m_known = now;
            m_list = list;
            Q_EMIT changed();
            for (const auto &id : fresh) {
                if (m_eager && !m_first && find(id).value(u"path"_s).toString().isEmpty()) {
                    mountNow(id, false);
                }
            }
            m_first = false;
        },
        [this](const QDBusMessage &) {
            m_known.clear();
            m_list.clear();
            Q_EMIT changed();
        });
}

void Drives::setEager(bool eager)
{
    if (eager != m_eager) {
        m_eager = eager;
        Q_EMIT eagerChanged();
    }
}

QVariantMap Drives::find(const QString &id) const
{
    for (const auto &one : m_list) {
        if (const auto map = one.toMap(); map.value(u"id"_s) == id) {
            return map;
        }
    }
    return {};
}

void Drives::mount(const QString &id)
{
    mountNow(id, true);
}

void Drives::mountNow(const QString &id, bool asked)
{
    const auto name = find(id).value(u"name"_s).toString();
    if (Session::isSimulated()) {
        Q_EMIT failed(name, tr("There is no such stick in the simulation."));
        return;
    }
    if (m_busy.contains(id)) {
        return;
    }
    m_busy << id;
    m_soon.start();
    call(
        id, fileSystem, u"Mount"_s,
        [this, id, name, asked](const QDBusMessage &reply) {
            m_busy.remove(id);
            m_soon.start();
            Q_EMIT mounted(id, name, reply.arguments().value(0).toString(), asked);
        },
        [this, id, name](const QDBusMessage &error) {
            m_busy.remove(id);
            m_soon.start();
            Q_EMIT failed(name, error.errorMessage());
        });
}

void Drives::eject(const QString &id)
{
    const auto drive = find(id);
    const auto name = drive.value(u"name"_s).toString();
    if (drive.isEmpty() || Session::isSimulated() || m_busy.contains(id)) {
        return;
    }
    m_busy << id;
    m_soon.start();
    const auto done = [this, id, name] {
        m_busy.remove(id);
        m_soon.start();
        Q_EMIT ejected(name);
    };
    call(
        id, fileSystem, u"Unmount"_s,
        [this, drive, done](const QDBusMessage &) {
            // Other parts of the same stick may still be in use.
            const auto others = std::ranges::count_if(m_list, [&drive](const QVariant &one) {
                const auto map = one.toMap();
                return map.value(u"drive"_s) == drive.value(u"drive"_s) && map.value(u"id"_s) != drive.value(u"id"_s)
                    && !map.value(u"path"_s).toString().isEmpty();
            });
            if (others > 0 || !drive.value(u"power"_s).toBool()) {
                done();
                return;
            }
            call(
                drive.value(u"drive"_s).toString(), driveInterface, u"PowerOff"_s,
                [done](const QDBusMessage &) { done(); }, [done](const QDBusMessage &) { done(); });
        },
        [this, id, name](const QDBusMessage &error) {
            m_busy.remove(id);
            m_soon.start();
            Q_EMIT failed(name, error.errorMessage());
        });
}
