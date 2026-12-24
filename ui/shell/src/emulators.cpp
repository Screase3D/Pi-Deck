#include "emulators.h"

#include "consoles.h"
#include "games.h"
#include "session.h"

#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJSEngine>
#include <QJsonDocument>
#include <QJsonObject>
#include <QNetworkReply>
#include <QSaveFile>
#include <QStandardPaths>
#include <algorithm>
#include <utility>

using namespace Qt::StringLiterals;

namespace {

/// No core comes close to that, packed.
constexpr qint64 largest = 128 << 20;

/// Whether a program with one of these names runs. The kernel keeps 15 letters.
bool runs(const QStringList &names)
{
    const auto folders = QDir(u"/proc"_s).entryList(QDir::Dirs | QDir::NoDotAndDotDot);
    return std::ranges::any_of(folders, [&names](const QString &folder) {
        QFile file(u"/proc/"_s + folder + u"/comm"_s);
        if (!folder.front().isDigit() || !file.open(QIODevice::ReadOnly)) {
            return false;
        }
        const auto comm = QString::fromUtf8(file.readAll()).trimmed();
        return std::ranges::any_of(names, [&comm](const QString &name) { return name.left(15) == comm; });
    });
}

QByteArray contents(const QString &path)
{
    QFile file(path);
    return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
}

bool replace(const QString &path, const QByteArray &data)
{
    QSaveFile file(path);
    return QDir().mkpath(QFileInfo(path).path()) && file.open(QIODevice::WriteOnly) && file.write(data) == data.size() && file.commit();
}

bool isFitted(const QByteArray &text, const Emulators::Emulator &emulator)
{
    return std::ranges::all_of(emulator.wishes, [&text](const settings::Wish &wish) {
        return settings::read(text, wish).compare(wish.value, Qt::CaseInsensitive) == 0;
    });
}

} // namespace

const QList<Emulators::Emulator> &Emulators::known()
{
    static const QList<Emulator> list{
        {u"ppsspp"_s,
         u"PPSSPP"_s,
         {u"PPSSPPSDL"_s, u"PPSSPPQt"_s, u"ppsspp"_s},
         u"org.ppsspp.PPSSPP"_s,
         u"ppsspp/PSP/SYSTEM/ppsspp.ini"_s,
         settings::Style::Plain,
         {
             // By itself it takes three times the size of a PSP for a screen
             // that is 1024 wide, more than twice the work for no more pixels.
             {u"Graphics"_s, u"InternalResolution"_s, u"2"_s},
             {u"Graphics"_s, u"FullScreen"_s, u"True"_s},
             // Pi-Deck has its own.
             {u"Control"_s, u"ShowTouchControls"_s, u"False"_s},
         }},
        {u"retroarch"_s,
         u"RetroArch"_s,
         {u"retroarch"_s},
         u"org.libretro.RetroArch"_s,
         u"retroarch/retroarch.cfg"_s,
         settings::Style::Quoted,
         {
             // Saved games go to the disk while playing, the deck has no
             // battery.
             {{}, u"autosave_interval"_s, u"30"_s},
             // Goes on where it was left.
             {{}, u"savestate_auto_save"_s, u"true"_s},
             {{}, u"savestate_auto_load"_s, u"true"_s},
             // Start and Select together open the menu, see INPUT_COMBO in the
             // source of RetroArch.
             {{}, u"input_menu_toggle_gamepad_combo"_s, u"4"_s},
             {{}, u"input_overlay_enable"_s, u"false"_s},
         }},
    };
    return list;
}

QString Emulators::fileOf(const Emulator &emulator)
{
    const auto place = Games::place();
    const bool own = std::ranges::any_of(emulator.commands, [&place](const QString &name) { return !place.command(name).isEmpty(); });
    if (own) {
        return QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + u'/' + emulator.file;
    }
    return place.flatpak(emulator.flatpak) ? u"%1/.var/app/%2/config/%3"_s.arg(QDir::homePath(), emulator.flatpak, emulator.file) : QString();
}

QString Emulators::memoryOf(const Emulator &emulator)
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + u"/pideck/before-"_s + emulator.id + u".json"_s;
}

Emulators *Emulators::create(QQmlEngine *, QJSEngine *)
{
    static auto *emulators = new Emulators(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(emulators, QJSEngine::CppOwnership);
    return emulators;
}

Emulators::Emulators(QObject *parent)
    : QObject(parent)
{
    m_worker.setMaxThreadCount(1);
    m_network.setRedirectPolicy(QNetworkRequest::NoLessSafeRedirectPolicy);
    if (Session::isSimulated()) {
        m_list = {QVariantMap{{u"id"_s, u"ppsspp"_s}, {u"name"_s, u"PPSSPP"_s}, {u"state"_s, u"usual"_s}},
                  QVariantMap{{u"id"_s, u"retroarch"_s}, {u"name"_s, u"RetroArch"_s}, {u"state"_s, u"fitted"_s}}};
    }
}

Emulators::~Emulators()
{
    m_worker.waitForDone();
}

void Emulators::refresh()
{
    if (Session::isSimulated()) {
        return;
    }
    m_worker.start([this] {
        QVariantList list;
        for (const auto &emulator : known()) {
            const auto file = fileOf(emulator);
            if (file.isEmpty()) {
                continue;
            }
            const auto text = contents(file);
            list << QVariantMap{{u"id"_s, emulator.id},
                                {u"name"_s, emulator.name},
                                {u"state"_s, text.isEmpty() ? u"new"_s : isFitted(text, emulator) ? u"fitted"_s : u"usual"_s}};
        }
        QMetaObject::invokeMethod(this, [this, list] {
            if (m_list != list) {
                m_list = list;
                Q_EMIT listChanged();
            }
        });
    });
}

void Emulators::fit(const QString &id, bool on)
{
    const auto it = std::ranges::find_if(known(), [&id](const Emulator &one) { return one.id == id; });
    if (it == known().cend()) {
        return;
    }
    if (Session::isSimulated()) {
        for (auto &one : m_list) {
            if (auto map = one.toMap(); map.value(u"id"_s) == id) {
                map[u"state"_s] = on ? u"fitted"_s : u"usual"_s;
                one = map;
            }
        }
        Q_EMIT listChanged();
        Q_EMIT fitted(it->name, on, {});
        return;
    }
    m_worker.start([this, on, emulator = *it] {
        const auto file = fileOf(emulator);
        const auto text = contents(file);
        QString reason;
        if (runs(emulator.commands)) {
            // It writes its settings when it ends, over everything.
            reason = u"running"_s;
        } else if (text.isEmpty()) {
            // Without its own file it would not find its folders.
            reason = u"failed"_s;
        } else if (on) {
            const auto last = QJsonDocument::fromJson(contents(memoryOf(emulator))).object();
            QJsonObject before;
            for (const auto &wish : emulator.wishes) {
                const auto value = settings::read(text, wish);
                const auto key = wish.section + u'/' + wish.key;
                // Still ours, so the way back leads further.
                const bool ours = last.contains(key) && value.compare(wish.value, Qt::CaseInsensitive) == 0;
                before[key] = ours ? last.value(key) : value.isNull() ? QJsonValue() : QJsonValue(value);
            }
            // The way back first.
            if ((!isFitted(text, emulator) && !replace(memoryOf(emulator), QJsonDocument(before).toJson()))
                || !replace(file, settings::write(text, emulator.wishes, emulator.style))) {
                reason = u"failed"_s;
            }
        } else {
            const auto before = QJsonDocument::fromJson(contents(memoryOf(emulator))).object();
            auto wishes = emulator.wishes;
            for (auto &wish : wishes) {
                // Without a note the program decides by itself again.
                wish.value = before.value(wish.section + u'/' + wish.key).toString(QString());
            }
            if (replace(file, settings::write(text, wishes, emulator.style))) {
                QFile::remove(memoryOf(emulator));
            } else {
                reason = u"failed"_s;
            }
        }
        QMetaObject::invokeMethod(this, [this, name = emulator.name, on, reason] {
            Q_EMIT fitted(name, on, reason);
            refresh();
        });
    });
}

bool Emulators::canFetch(const QString &console) const
{
    const auto *known = consoles::find(console);
    if (!known || known->cores.isEmpty() || cores::processor().isEmpty()) {
        return false;
    }
    const auto place = Games::place();
    return !Session::isSimulated() && (!place.command(u"retroarch"_s).isEmpty() || place.flatpak(u"org.libretro.RetroArch"_s));
}

void Emulators::fetch(const QString &console)
{
    if (!m_fetching.isEmpty() || !canFetch(console)) {
        return;
    }
    const auto place = Games::place();
    m_folder = (place.command(u"retroarch"_s).isEmpty() ? place.flatpakCores : place.cores).first();
    m_cores = consoles::find(console)->cores;
    m_fetching = console;
    Q_EMIT fetchingChanged();
    tryNext();
}

/// Not every core exists for every processor.
void Emulators::tryNext()
{
    if (m_cores.isEmpty()) {
        finish(u"missing"_s);
        return;
    }
    // The server that the updater inside RetroArch uses, see
    // DEFAULT_BUILDBOT_SERVER_URL in its source.
    static const auto other = qEnvironmentVariable("PIDECK_CORES");
    const auto server = other.isEmpty() ? u"https://buildbot.libretro.com/nightly/linux/%1/latest"_s.arg(cores::processor()) : other;
    const auto core = m_cores.takeFirst() + u"_libretro.so"_s;
    QNetworkRequest request(QUrl(server + u'/' + core + u".zip"_s));
    request.setTransferTimeout(20'000);
    auto *reply = m_network.get(request);
    m_reply = reply;
    connect(reply, &QNetworkReply::downloadProgress, this, [reply](qint64 got, qint64 all) {
        if (std::max(got, all) > largest) {
            reply->abort();
        }
    });
    connect(reply, &QNetworkReply::finished, this, [this, reply, core] {
        reply->deleteLater();
        if (m_fetching.isEmpty()) {
            return;
        }
        if (reply->error() == QNetworkReply::ContentNotFoundError) {
            tryNext();
        } else if (reply->error() != QNetworkReply::NoError) {
            finish(u"offline"_s);
        } else {
            keep(reply->readAll(), core);
        }
    });
}

void Emulators::keep(const QByteArray &archive, const QString &core)
{
    m_worker.start([this, archive, core, folder = m_folder] {
        const auto data = cores::unpack(archive, core.toUtf8());
        const auto reason = !cores::isLibrary(data) ? u"broken"_s : !replace(folder + u'/' + core, data) ? u"disk"_s : QString();
        QMetaObject::invokeMethod(this, [this, reason] { finish(reason); });
    });
}

void Emulators::finish(const QString &reason)
{
    if (m_fetching.isEmpty()) {
        return;
    }
    const auto console = std::exchange(m_fetching, QString());
    Q_EMIT fetchingChanged();
    if (reason.isEmpty()) {
        Q_EMIT fetched(console);
    } else {
        Q_EMIT fetchFailed(console, reason);
    }
}

void Emulators::stop()
{
    m_fetching.clear();
    if (m_reply) {
        m_reply->abort();
    }
    Q_EMIT fetchingChanged();
}
