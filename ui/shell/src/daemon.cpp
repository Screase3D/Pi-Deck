#include "daemon.h"

#include <QDBusMessage>
#include <QDBusPendingCall>
#include <QDBusPendingCallWatcher>
#include <QDBusServiceWatcher>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonValue>
#include <QQmlEngine>
#include <algorithm>

using namespace Qt::StringLiterals;

namespace {

const auto service = u"io.github.screase3d.PiDeck1"_s;
const auto objectPath = u"/io/github/screase3d/PiDeck1"_s;
// Reading is quick, but the first call may have to start the daemon.
constexpr int readTimeout = 10'000;
// The user may have to type a password.
constexpr int changeTimeout = 120'000;
// A package is downloaded before the call returns.
constexpr int installTimeout = 30 * 60'000;
constexpr int journalEntries = 100;

bool sessionBus = false;

QJsonDocument parse(const QVariantList &answer)
{
    return QJsonDocument::fromJson(answer.value(0).toString().toUtf8());
}

} // namespace

void Daemon::useSessionBus()
{
    sessionBus = true;
}

Daemon *Daemon::instance()
{
    static auto *daemon = new Daemon(sessionBus ? QDBusConnection::sessionBus() : QDBusConnection::systemBus());
    return daemon;
}

Daemon *Daemon::create(QQmlEngine *, QJSEngine *)
{
    QJSEngine::setObjectOwnership(instance(), QJSEngine::CppOwnership);
    return instance();
}

Daemon::Daemon(const QDBusConnection &bus)
    : m_bus(bus)
{
    auto *watcher = new QDBusServiceWatcher(service, m_bus, QDBusServiceWatcher::WatchForOwnerChange, this);
    connect(watcher, &QDBusServiceWatcher::serviceUnregistered, this, [this] { setConnected(false); });
    connect(watcher, &QDBusServiceWatcher::serviceRegistered, this, &Daemon::loadAll);

    m_bus.connect(service, objectPath, service + u".Settings"_s, u"Changed"_s, this, SLOT(onSettingChanged(QString)));
    m_bus.connect(service, objectPath, service + u".Updates"_s, u"StatusChanged"_s, this,
                  SLOT(onUpdateStatus(QString)));

    m_bus.connect(service, objectPath, service + u".Apps"_s, u"StatusChanged"_s, this, SLOT(onAppStatus(QString)));

    m_bus.connect(service, objectPath, service + u".Sensors"_s, u"Alert"_s, this, SLOT(onAlert(QString)));

    m_bus.connect(service, objectPath, service + u".Shares"_s, u"Changed"_s, this, SLOT(loadShares()));
    m_bus.connect(service, objectPath, service + u".Assistant"_s, u"Changed"_s, this, SLOT(onAssistantChanged()));

    m_timer.setInterval(1000);
    connect(&m_timer, &QTimer::timeout, this, &Daemon::poll);
    m_timer.start();
    loadAll();
}

void Daemon::setHistoryPoints(int points)
{
    if (points == m_historyPoints) {
        return;
    }
    m_historyPoints = points;
    Q_EMIT historyPointsChanged();
    loadHistory();
}

void Daemon::setBootWatched(bool watched)
{
    if (watched == m_bootWatched) {
        return;
    }
    m_bootWatched = watched;
    Q_EMIT bootWatchedChanged();
    if (watched) {
        loadBoot();
    }
}

void Daemon::setPaused(bool paused)
{
    if (paused == m_paused) {
        return;
    }
    m_paused = paused;
    Q_EMIT pausedChanged();
    if (paused) {
        m_timer.stop();
    } else {
        m_timer.start();
        poll();
    }
}

void Daemon::call(const char *interface, const char *method, const QVariantList &arguments, int timeoutMs,
                  Handler handler, ErrorHandler onError)
{
    auto message = QDBusMessage::createMethodCall(service, objectPath, service + u'.' + QLatin1StringView(interface),
                                                  QLatin1StringView(method));
    message.setArguments(arguments);
    message.setInteractiveAuthorizationAllowed(true);
    auto *watcher = new QDBusPendingCallWatcher(m_bus.asyncCall(message, timeoutMs), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this,
            [this, watcher, timeoutMs, handler = std::move(handler), onError = std::move(onError)] {
                watcher->deleteLater();
                const auto reply = watcher->reply();
                if (reply.type() != QDBusMessage::ErrorMessage) {
                    setConnected(true);
                    handler(reply.arguments());
                    return;
                }
                const QDBusError error(reply);
                // Errors of the daemon itself carry its own prefix. A long task
                // that takes even longer does not mean that it is gone.
                const bool slow = error.type() == QDBusError::NoReply && timeoutMs > readTimeout;
                if (!error.name().startsWith(service) && !slow) {
                    setConnected(false);
                }
                if (onError) {
                    onError(error);
                }
            });
}

void Daemon::act(const QString &action, const char *interface, const char *method, const QVariantList &arguments,
                 int timeoutMs)
{
    call(
        interface, method, arguments, timeoutMs,
        [this, action](const QVariantList &answer) {
            loadJournal();
            loadBoot();
            Q_EMIT done(action, answer.value(0).toLongLong());
        },
        [this, action](const QDBusError &error) {
            loadJournal();
            Q_EMIT failed(action, error.name().section(u'.', -1), error.message());
        });
}

QString Daemon::json(const QVariant &value)
{
    QVariant plain = value;
    if (plain.metaType() == QMetaType::fromType<QJSValue>()) {
        plain = plain.value<QJSValue>().toVariant();
    }
    return QString::fromUtf8(
        QJsonDocument(QJsonObject::fromVariantMap(plain.toMap())).toJson(QJsonDocument::Compact));
}

void Daemon::previewApp(const QString &id)
{
    call(
        "Apps", "Preview", {id}, changeTimeout,
        [this, id](const QVariantList &answer) { Q_EMIT previewed(id, parse(answer).object().toVariantMap()); },
        [this](const QDBusError &error) {
            Q_EMIT failed(u"preview"_s, error.name().section(u'.', -1), error.message());
        });
}

void Daemon::previewUpgrade()
{
    call(
        "Apps", "PreviewUpgrade", {}, changeTimeout,
        [this](const QVariantList &answer) { Q_EMIT upgradePreviewed(parse(answer).object().toVariantMap()); },
        [this](const QDBusError &error) {
            Q_EMIT failed(u"upgrade"_s, error.name().section(u'.', -1), error.message());
        });
}

void Daemon::upgradeSystem()
{
    act(u"upgrade"_s, "Apps", "Upgrade", {u"ui"_s}, changeTimeout);
}

void Daemon::previewRepair()
{
    call(
        "Apps", "PreviewRepair", {}, changeTimeout,
        [this](const QVariantList &answer) { Q_EMIT repairPreviewed(parse(answer).object().toVariantMap()); },
        [this](const QDBusError &error) {
            Q_EMIT failed(u"repair"_s, error.name().section(u'.', -1), error.message());
        });
}

void Daemon::repairPackages()
{
    act(u"repair"_s, "Apps", "Repair", {u"ui"_s}, changeTimeout);
}

void Daemon::askTimezones()
{
    call("Settings", "Timezones", {}, readTimeout,
         [this](const QVariantList &answer) { Q_EMIT timezonesFound(answer.value(0).toStringList()); });
}

void Daemon::askLanguages()
{
    call("Settings", "Languages", {}, readTimeout,
         [this](const QVariantList &answer) { Q_EMIT languagesFound(answer.value(0).toStringList()); });
}

void Daemon::askLeftovers()
{
    call("Apps", "Leftovers", {}, changeTimeout, [this](const QVariantList &answer) {
        m_leftovers = parse(answer).object().toVariantMap();
        Q_EMIT leftoversChanged();
    });
}

void Daemon::loadPrograms()
{
    m_programsAsked = true;
    call("Apps", "Programs", {}, changeTimeout, [this](const QVariantList &answer) {
        m_programs = parse(answer).array().toVariantList();
        Q_EMIT programsChanged();
    });
}

void Daemon::loadServices()
{
    m_servicesAsked = true;
    call("Settings", "Services", {}, changeTimeout, [this](const QVariantList &answer) {
        m_services = parse(answer).array().toVariantList();
        Q_EMIT servicesChanged();
    });
}

void Daemon::previewRemoval(const QStringList &ids)
{
    const auto list = QString::fromUtf8(QJsonDocument(QJsonArray::fromStringList(ids)).toJson(QJsonDocument::Compact));
    call(
        "Apps", "PreviewRemoval", {list}, changeTimeout,
        [this](const QVariantList &answer) { Q_EMIT removalPreviewed(parse(answer).object().toVariantMap()); },
        [this](const QDBusError &error) {
            Q_EMIT failed(u"preview"_s, error.name().section(u'.', -1), error.message());
        });
}

void Daemon::selfTest(const QString &id)
{
    call(
        "SelfTest", "Run", {id}, changeTimeout,
        [this](const QVariantList &answer) { Q_EMIT selfTested(parse(answer).object().toVariantMap()); },
        [this, id](const QDBusError &error) {
            Q_EMIT selfTested({{u"id"_s, id}, {u"outcome"_s, u"failed"_s}, {u"reason"_s, QString()}, {u"facts"_s, error.message()}});
        });
}

void Daemon::loadShares()
{
    call("Shares", "List", {}, readTimeout, [this](const QVariantList &answer) {
        m_shares = parse(answer).array().toVariantList();
        Q_EMIT sharesChanged();
    });
}

void Daemon::addShare(const QVariantMap &wish)
{
    const auto text = QString::fromUtf8(QJsonDocument(QJsonObject::fromVariantMap(wish)).toJson(QJsonDocument::Compact));
    call(
        "Shares", "Add", {text, u"ui"_s}, changeTimeout,
        [this](const QVariantList &answer) {
            loadShares();
            loadJournal();
            Q_EMIT shareAdded(answer.value(0).toString());
        },
        [this](const QDBusError &error) { Q_EMIT shareFailed(error.message()); });
}

void Daemon::removeShare(const QString &id)
{
    call(
        "Shares", "Remove", {id, u"ui"_s}, changeTimeout,
        [this](const QVariantList &) {
            loadShares();
            loadJournal();
        },
        [this](const QDBusError &error) {
            Q_EMIT failed(u"change"_s, error.name().section(u'.', -1), error.message());
        });
}

void Daemon::loadHost()
{
    call("Settings", "Host", {}, readTimeout, [this](const QVariantList &answer) {
        m_host = parse(answer).object().toVariantMap();
        Q_EMIT hostChanged();
    });
}

void Daemon::loadTweaks()
{
    call("Settings", "Tweaks", {}, readTimeout, [this](const QVariantList &answer) {
        m_tweaks = parse(answer).object().toVariantMap();
        Q_EMIT tweaksChanged();
    });
}

void Daemon::installApp(const QString &id)
{
    act(u"app-install"_s, "Apps", "Install", {id, u"ui"_s}, changeTimeout);
}

void Daemon::removeApp(const QString &id)
{
    act(u"app-remove"_s, "Apps", "Remove", {id, u"ui"_s}, changeTimeout);
}

void Daemon::tryBoot(const QVariant &config)
{
    act(u"try"_s, "Boot", "TryOut", {json(config)}, changeTimeout);
}

void Daemon::keepBoot()
{
    act(u"keep"_s, "Boot", "Keep", {u"ui"_s}, changeTimeout);
}

void Daemon::cancelBoot()
{
    act(u"cancel"_s, "Boot", "Cancel", {}, changeTimeout);
}

void Daemon::searchClock(int mhz, int millivolts)
{
    act(u"search"_s, "Boot", "Search", {json(QVariantMap{{u"mhz"_s, mhz}, {u"mv"_s, millivolts}})}, changeTimeout);
}

void Daemon::stressTest(int seconds)
{
    act(u"test"_s, "Boot", "Test", {QVariant::fromValue(quint32(seconds))}, changeTimeout);
}

void Daemon::change(const QString &key, const QVariant &value)
{
    QVariant plain = value;
    if (plain.metaType() == QMetaType::fromType<QJSValue>()) {
        plain = plain.value<QJSValue>().toVariant();
    }
    const QJsonObject setting{{u"key"_s, key}, {u"value"_s, QJsonValue::fromVariant(plain)}};
    const auto text = QString::fromUtf8(QJsonDocument(setting).toJson(QJsonDocument::Compact));
    act(u"change"_s, "Settings", "Set", {text, u"ui"_s}, changeTimeout);
}

void Daemon::undo(qint64 entry)
{
    // Taking back an update downloads the previous version.
    act(u"undo"_s, "Journal", "Undo", {entry, u"ui"_s}, installTimeout);
}

void Daemon::checkForUpdate()
{
    act(u"check"_s, "Updates", "Check", {}, changeTimeout);
}

void Daemon::installUpdate()
{
    act(u"install"_s, "Updates", "Install", {u"ui"_s}, installTimeout);
}

void Daemon::retry()
{
    loadAll();
}

void Daemon::setConnected(bool connected)
{
    if (connected == m_connected && m_asked) {
        return;
    }
    const bool back = connected && !m_connected && m_asked;
    m_connected = connected;
    m_asked = true;
    Q_EMIT connectedChanged();
    if (!connected) {
        // Old readings must not look like current ones.
        m_snapshot.clear();
        m_history.clear();
        Q_EMIT snapshotChanged();
        Q_EMIT historyChanged();
    }
    if (back) {
        loadAll();
    }
}

void Daemon::poll()
{
    // A slow answer must not lead to a queue of calls.
    if (m_waiting) {
        return;
    }
    m_waiting = true;
    call(
        "Sensors", "Snapshot", {}, readTimeout,
        [this](const QVariantList &answer) {
            m_waiting = false;
            m_snapshot = parse(answer).object().toVariantMap();
            Q_EMIT snapshotChanged();
        },
        [this](const QDBusError &) { m_waiting = false; });
    loadHistory();
    if (--m_bootDue <= 0) {
        // Set again by the answer.
        m_bootDue = 5;
        loadBoot();
    }
}

void Daemon::loadBoot()
{
    call("Boot", "Status", {}, readTimeout, [this](const QVariantList &answer) {
        const auto all = parse(answer).object().toVariantMap();
        m_boot = all.value(u"status"_s).toMap();
        m_bootLimits = all.value(u"limits"_s).toMap();
        // Something is going on that every page tells about.
        const bool busy = !m_boot.value(u"restart_in"_s).isNull() || !m_boot.value(u"trial"_s).isNull()
            || m_boot.value(u"test"_s).toMap().value(u"running"_s).toBool();
        m_bootDue = m_bootWatched || busy ? 1 : 5;
        Q_EMIT bootChanged();
    });
}

void Daemon::loadHistory()
{
    if (m_historyPoints <= 0) {
        return;
    }
    call("Sensors", "History", {QVariant::fromValue(quint32(m_historyPoints))}, readTimeout,
         [this](const QVariantList &answer) {
             m_history = parse(answer).array().toVariantList();
             Q_EMIT historyChanged();
         });
}

void Daemon::loadAll()
{
    poll();
    call("Sensors", "Machine", {}, readTimeout, [this](const QVariantList &answer) {
        m_machine = parse(answer).object().toVariantMap();
        Q_EMIT machineChanged();
    });
    loadSettings();
    loadJournal();
    loadUpdate();
    loadBoot();
    loadApps();
    loadAlerts();
    loadAssistant();
    loadHost();
    loadShares();
}

void Daemon::loadSettings()
{
    call("Settings", "Get", {}, readTimeout, [this](const QVariantList &answer) {
        m_settings = parse(answer).object().toVariantMap();
        Q_EMIT settingsChanged();
        sortFindings();
    });
}

/// The settings decide and not the report, so that a change counts at once.
void Daemon::sortFindings()
{
    // See `Severity` in health.rs, the worst first.
    static const QStringList ranks{u"problem"_s, u"warning"_s, u"hint"_s};
    const auto hidden = m_settings.value(u"config"_s).toMap().value(u"hidden"_s).toMap();
    const auto all = m_assistant.value(u"report"_s).toMap().value(u"findings"_s).toList();
    QVariantList shown;
    QVariantList rest;
    for (const auto &one : all) {
        const auto finding = one.toMap();
        const auto from = hidden.value(finding.value(u"id"_s).toString()).toString();
        const bool hides = !from.isEmpty() && ranks.indexOf(finding.value(u"severity"_s).toString()) >= ranks.indexOf(from);
        (hides ? rest : shown) << one;
    }
    if (shown != m_findings || rest != m_hidden) {
        m_findings = shown;
        m_hidden = rest;
        Q_EMIT findingsChanged();
    }
}

void Daemon::hideFinding(const QVariantMap &finding, bool hide)
{
    change(u"hide"_s, QVariantMap{{u"id"_s, finding.value(u"id"_s)}, {u"from"_s, hide ? finding.value(u"severity"_s) : QVariant()}});
}

void Daemon::loadJournal()
{
    call("Journal", "List", {QVariant::fromValue(quint32(journalEntries))}, readTimeout,
         [this](const QVariantList &answer) {
             m_journal = parse(answer).array().toVariantList();
             Q_EMIT journalChanged();
         });
}

void Daemon::loadUpdate()
{
    call("Updates", "Status", {}, readTimeout,
         [this](const QVariantList &answer) { onUpdateStatus(answer.value(0).toString()); });
}

void Daemon::onSettingChanged(const QString &key)
{
    if (QStringList{u"hostname"_s, u"timezone"_s, u"language"_s, u"keyboard"_s, u"wifi-country"_s, u"ssh"_s, u"session"_s}.contains(key)) {
        loadHost();
    }
    if (key == "tweak"_L1 || key == "service"_L1) {
        loadTweaks();
    }
    if (key == "service"_L1 && m_servicesAsked) {
        loadServices();
    }
    loadSettings();
    loadJournal();
    loadBoot();
    poll();
}

void Daemon::loadAssistant()
{
    call("Assistant", "Status", {}, readTimeout, [this](const QVariantList &answer) {
        m_assistant = parse(answer).object().toVariantMap();
        Q_EMIT assistantChanged();
        sortFindings();
        const auto proposals = m_assistant.value(u"proposals"_s).toList();
        // The daemon counts from the beginning after a restart.
        if (proposals.isEmpty()) {
            m_lastProposal = 0;
        }
        for (const auto &one : proposals) {
            const auto proposal = one.toMap();
            const int id = proposal.value(u"id"_s).toInt();
            if (id > m_lastProposal && proposal.value(u"state"_s) == u"waiting"_s) {
                Q_EMIT proposed(proposal);
            }
            m_lastProposal = std::max(m_lastProposal, id);
        }
    });
}

void Daemon::onAssistantChanged()
{
    loadAssistant();
}

void Daemon::checkHealth()
{
    if (m_checking) {
        return;
    }
    m_checking = true;
    Q_EMIT checkingChanged();
    const auto over = [this] {
        m_checking = false;
        Q_EMIT checkingChanged();
    };
    call(
        "Assistant", "Check", {}, changeTimeout, [over](const QVariantList &) { over(); },
        [this, over](const QDBusError &error) {
            over();
            Q_EMIT failed(u"check-health"_s, error.name().section(u'.', -1), error.message());
        });
}

void Daemon::decide(int proposal, bool accept)
{
    act(accept ? u"decide"_s : u"refuse"_s, "Assistant", "Decide", {uint(proposal), accept}, changeTimeout);
}

void Daemon::carryOut(const QVariant &request)
{
    act(u"remedy"_s, "Assistant", "CarryOut", {json(request), u"ui"_s}, changeTimeout);
}

void Daemon::loadAlerts()
{
    call("Sensors", "Alerts", {}, readTimeout, [this](const QVariantList &answer) {
        m_alerts = parse(answer).array().toVariantList();
        std::reverse(m_alerts.begin(), m_alerts.end());
        Q_EMIT alertsChanged();
    });
}

void Daemon::onAlert(const QString &alert)
{
    const auto found = QJsonDocument::fromJson(alert.toUtf8()).object().toVariantMap();
    m_alerts.prepend(found);
    Q_EMIT alertsChanged();
    Q_EMIT alerted(found.value(u"kind"_s).toString(), found.value(u"temp_c"_s));
}

void Daemon::loadApps()
{
    call("Apps", "List", {}, readTimeout, [this](const QVariantList &answer) {
        m_apps = parse(answer).array().toVariantList();
        Q_EMIT appsChanged();
    });
    call("Apps", "Status", {}, readTimeout, [this](const QVariantList &answer) {
        m_appStatus = parse(answer).object().toVariantMap();
        Q_EMIT appStatusChanged();
    });
}

void Daemon::onAppStatus(const QString &status)
{
    const auto before = m_appStatus.value(u"phase"_s).toString();
    m_appStatus = QJsonDocument::fromJson(status.toUtf8()).object().toVariantMap();
    Q_EMIT appStatusChanged();
    if (m_appStatus.value(u"phase"_s) == u"idle"_s && before != u"idle"_s) {
        loadApps();
        loadJournal();
        if (m_programsAsked) {
            loadPrograms();
        }
        // An installation may bring a service, and another one may go.
        if (m_servicesAsked) {
            loadServices();
        }
        if (before == u"cleaning"_s) {
            Q_EMIT cleaned(m_appStatus.value(u"fault"_s).toString());
            return;
        }
        if (before == u"upgrading"_s) {
            Q_EMIT upgradeFinished(m_appStatus.value(u"fault"_s).toString());
            return;
        }
        if (before == u"repairing"_s) {
            checkHealth();
            Q_EMIT repaired(m_appStatus.value(u"fault"_s).toString());
            return;
        }
        if (m_appStatus.value(u"app"_s).toString().isEmpty()) {
            Q_EMIT programsMoved(before == u"installing"_s, m_appStatus.value(u"fault"_s).toString());
            return;
        }
        Q_EMIT appFinished(m_appStatus.value(u"app"_s).toString(), before == u"installing"_s,
                           m_appStatus.value(u"fault"_s).toString());
    }
}

void Daemon::onUpdateStatus(const QString &status)
{
    m_update = QJsonDocument::fromJson(status.toUtf8()).object().toVariantMap();
    Q_EMIT updateChanged();
}
