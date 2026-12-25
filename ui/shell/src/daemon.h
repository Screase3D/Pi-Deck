// Connection to pideckd. Every call is asynchronous, the interface never waits.
#pragma once

#include <QDBusConnection>
#include <QDBusError>
#include <QObject>
#include <QTimer>
#include <QVariantList>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>
#include <functional>

class QJSEngine;
class QQmlEngine;

class Daemon : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON

    Q_PROPERTY(bool connected READ connected NOTIFY connectedChanged)
    /// False until the first answer or failure, so that nothing flashes at start.
    Q_PROPERTY(bool asked READ asked NOTIFY connectedChanged)
    Q_PROPERTY(QVariantMap snapshot READ snapshot NOTIFY snapshotChanged)
    Q_PROPERTY(QVariantMap machine READ machine NOTIFY machineChanged)
    Q_PROPERTY(QVariantMap settings READ settings NOTIFY settingsChanged)
    Q_PROPERTY(QVariantMap update READ update NOTIFY updateChanged)
    Q_PROPERTY(QVariantList journal READ journal NOTIFY journalChanged)
    /// `level`, `proposals` and `report`, see `AssistantApi::status`.
    Q_PROPERTY(QVariantMap assistant READ assistant NOTIFY assistantChanged)
    /// What the last check has found, without what the user has hidden.
    Q_PROPERTY(QVariantList findings READ findings NOTIFY findingsChanged)
    Q_PROPERTY(QVariantList hiddenFindings READ hiddenFindings NOTIFY findingsChanged)
    /// The health check is running.
    Q_PROPERTY(bool checking READ checking NOTIFY checkingChanged)
    /// Earlier warnings with `time`, `kind` and `temp_c`, newest first.
    Q_PROPERTY(QVariantList alerts READ alerts NOTIFY alertsChanged)
    Q_PROPERTY(QVariantList history READ history NOTIFY historyChanged)
    /// The catalogue: maps with `id`, `name`, `group`, `de`, `en`, `origin` and
    /// `installed`.
    Q_PROPERTY(QVariantList apps READ apps NOTIFY appsChanged)
    /// Name, time and start of the computer, see `pideck_core::host::HostState`.
    Q_PROPERTY(QVariantMap host READ host NOTIFY hostChanged)
    /// Switches of the system, see `Overview` in crates/pideck-core/src/tweak.rs.
    /// Only there after `loadTweaks`.
    Q_PROPERTY(QVariantMap tweaks READ tweaks NOTIFY tweaksChanged)
    /// Bytes that could be freed: `downloads`, `orphans`, `log`, and `names` of
    /// the packages. Empty until `askLeftovers` is answered.
    /// Shared folders of a NAS, see `shares::Listed` of the daemon.
    Q_PROPERTY(QVariantList shares READ shares NOTIFY sharesChanged)
    /// What could be uninstalled, and services that can be switched. Empty
    /// until somebody asks for them.
    Q_PROPERTY(QVariantList programs READ programs NOTIFY programsChanged)
    Q_PROPERTY(QVariantList services READ services NOTIFY servicesChanged)
    Q_PROPERTY(QVariantMap leftovers READ leftovers NOTIFY leftoversChanged)
    /// The running job with `phase`, `app`, `progress` and `fault`.
    Q_PROPERTY(QVariantMap appStatus READ appStatus NOTIFY appStatusChanged)
    /// Clock, trial, stress test and search, see `pideck_core::trial::BootStatus`.
    Q_PROPERTY(QVariantMap boot READ boot NOTIFY bootChanged)
    Q_PROPERTY(QVariantMap bootLimits READ bootLimits NOTIFY bootChanged)
    /// Somebody looks at `boot`, so it is read every second.
    Q_PROPERTY(bool bootWatched READ bootWatched WRITE setBootWatched NOTIFY bootWatchedChanged)
    /// Points wanted in `history`. Zero saves the call.
    Q_PROPERTY(int historyPoints READ historyPoints WRITE setHistoryPoints NOTIFY historyPointsChanged)
    /// No polling while another program is in front.
    Q_PROPERTY(bool paused READ paused WRITE setPaused NOTIFY pausedChanged)

public:
    /// Has to be set before the first use.
    static void useSessionBus();
    static Daemon *instance();
    static Daemon *create(QQmlEngine *, QJSEngine *);

    bool connected() const { return m_connected; }
    bool asked() const { return m_asked; }
    QVariantMap snapshot() const { return m_snapshot; }
    QVariantMap machine() const { return m_machine; }
    QVariantMap settings() const { return m_settings; }
    QVariantMap update() const { return m_update; }
    QVariantList journal() const { return m_journal; }
    QVariantList history() const { return m_history; }
    QVariantMap assistant() const { return m_assistant; }
    QVariantList findings() const { return m_findings; }
    QVariantList hiddenFindings() const { return m_hidden; }
    /// Hides a finding until it gets worse, or shows it again.
    Q_INVOKABLE void hideFinding(const QVariantMap &finding, bool hide);
    bool checking() const { return m_checking; }
    QVariantList alerts() const { return m_alerts; }
    QVariantList apps() const { return m_apps; }
    QVariantMap host() const { return m_host; }
    QVariantMap tweaks() const { return m_tweaks; }
    QVariantList shares() const { return m_shares; }
    QVariantMap leftovers() const { return m_leftovers; }
    QVariantList programs() const { return m_programs; }
    QVariantList services() const { return m_services; }
    QVariantMap appStatus() const { return m_appStatus; }
    QVariantMap boot() const { return m_boot; }
    QVariantMap bootLimits() const { return m_bootLimits; }
    bool bootWatched() const { return m_bootWatched; }
    void setBootWatched(bool watched);
    int historyPoints() const { return m_historyPoints; }
    bool paused() const { return m_paused; }
    void setHistoryPoints(int points);
    void setPaused(bool paused);

    /// Changes one setting, see `pideck_core::Setting`.
    Q_INVOKABLE void change(const QString &key, const QVariant &value);
    Q_INVOKABLE void undo(qint64 entry);
    Q_INVOKABLE void checkForUpdate();
    Q_INVOKABLE void installUpdate();
    Q_INVOKABLE void retry();
    /// Asks how much an installation would bring, the answer is `previewed`.
    Q_INVOKABLE void previewApp(const QString &id);
    /// Looks for updates of the system, the answer is `upgradePreviewed`.
    Q_INVOKABLE void previewUpgrade();
    Q_INVOKABLE void upgradeSystem();
    /// What a repair of the packages means, the answer is `repairPreviewed`.
    Q_INVOKABLE void previewRepair();
    Q_INVOKABLE void repairPackages();
    /// The answer is `timezonesFound`.
    Q_INVOKABLE void askTimezones();
    /// The answer is `languagesFound`.
    Q_INVOKABLE void askLanguages();
    Q_INVOKABLE void loadHost();
    Q_INVOKABLE void loadTweaks();
    Q_INVOKABLE void askLeftovers();
    Q_INVOKABLE void loadPrograms();
    Q_INVOKABLE void loadServices();
    /// Asks what else would go, the answer is `removalPreviewed`.
    Q_INVOKABLE void previewRemoval(const QStringList &ids);
    /// `host`, `name`, `user` and `password`. Answers with `shareAdded` or
    /// `shareFailed`.
    Q_INVOKABLE void addShare(const QVariantMap &wish);
    Q_INVOKABLE void removeShare(const QString &id);
    Q_INVOKABLE void installApp(const QString &id);
    Q_INVOKABLE void removeApp(const QString &id);
    /// Looks for troubles, the result is in `assistant`.
    Q_INVOKABLE void checkHealth();
    /// Carries out one check of the self test, the answer is `selfTested`.
    Q_INVOKABLE void selfTest(const QString &id);
    /// Answers a suggestion of the assistant.
    Q_INVOKABLE void decide(int proposal, bool accept);
    /// Carries out the remedy of a finding.
    Q_INVOKABLE void carryOut(const QVariant &request);
    /// Restarts the deck once with new settings.
    Q_INVOKABLE void tryBoot(const QVariant &config);
    Q_INVOKABLE void keepBoot();
    /// Ends a trial, a search and a stress test.
    Q_INVOKABLE void cancelBoot();
    Q_INVOKABLE void searchClock(int mhz, int millivolts);
    Q_INVOKABLE void stressTest(int seconds);

public Q_SLOTS:
    void loadShares();

Q_SIGNALS:
    void connectedChanged();
    void snapshotChanged();
    void machineChanged();
    void settingsChanged();
    void updateChanged();
    void journalChanged();
    void historyChanged();
    void assistantChanged();
    void findingsChanged();
    void checkingChanged();
    /// A new suggestion waits.
    void proposed(const QVariantMap &proposal);
    void alertsChanged();
    /// Also comes while another program is in front.
    void alerted(const QString &kind, const QVariant &temperature);
    void appsChanged();
    void hostChanged();
    void tweaksChanged();
    /// The updates of the system are through, `fault` is empty if they worked.
    void upgradeFinished(const QString &fault);
    /// `unfinished`, `install`, `upgrade` and `remove`.
    void repairPreviewed(const QVariantMap &repair);
    /// The packages are in order again, `fault` is empty if it worked.
    void repaired(const QString &fault);
    void leftoversChanged();
    void programsChanged();
    /// `id`, `outcome`, `reason` and `facts`.
    void selfTested(const QVariantMap &answer);
    void servicesChanged();
    void removalPreviewed(const QVariantMap &removal);
    /// Programs beyond the catalogue are gone or back.
    void programsMoved(bool installed, const QString &fault);
    void sharesChanged();
    void shareAdded(const QString &id);
    /// `reason` is `password`, `missing`, `unreachable` or a message.
    void shareFailed(const QString &reason);
    /// Something was deleted, or not.
    void cleaned(const QString &fault);
    void timezonesFound(const QStringList &zones);
    void languagesFound(const QStringList &languages);
    void upgradePreviewed(const QVariantMap &preview);
    void appStatusChanged();
    /// A job is over, `fault` is empty if it went well.
    void appFinished(const QString &id, bool installed, const QString &fault);
    void previewed(const QString &id, const QVariantMap &preview);
    void bootChanged();
    void bootWatchedChanged();
    void historyPointsChanged();
    void pausedChanged();
    /// `action` names the call: `change`, `undo`, `check`, `install`, `try`,
    /// `keep`, `cancel`, `search`, `test`, `app-install`, `app-remove`,
    /// `decide`, `refuse`, `remedy`, `upgrade` or `repair`. `entry` is 0 if nothing had to
    /// change.
    void done(const QString &action, qint64 entry);
    /// `kind` is the last part of the D-Bus error name.
    void failed(const QString &action, const QString &kind, const QString &message);

private:
    explicit Daemon(const QDBusConnection &bus);

    using Handler = std::function<void(const QVariantList &)>;
    using ErrorHandler = std::function<void(const QDBusError &)>;
    void call(const char *interface, const char *method, const QVariantList &arguments, int timeoutMs,
              Handler handler, ErrorHandler onError = {});
    void act(const QString &action, const char *interface, const char *method, const QVariantList &arguments,
             int timeoutMs);
    static QString json(const QVariant &value);
    void setConnected(bool connected);
    void poll();
    void loadHistory();
    void loadBoot();
    void loadApps();
    void loadAlerts();
    void loadAssistant();
    void loadAll();
    void loadSettings();
    void sortFindings();
    void loadJournal();
    void loadUpdate();

private Q_SLOTS:
    void onSettingChanged(const QString &key);
    void onUpdateStatus(const QString &status);
    void onAppStatus(const QString &status);
    void onAlert(const QString &alert);
    void onAssistantChanged();

private:
    QDBusConnection m_bus;
    QTimer m_timer;
    bool m_connected = false;
    bool m_asked = false;
    bool m_waiting = false;
    bool m_paused = false;
    bool m_bootWatched = false;
    int m_bootDue = 0;
    QVariantMap m_boot;
    QVariantList m_apps;
    QVariantList m_alerts;
    QVariantMap m_assistant;
    QVariantList m_findings;
    QVariantList m_hidden;
    int m_lastProposal = 0;
    bool m_checking = false;
    QVariantMap m_host;
    QVariantMap m_tweaks;
    QVariantMap m_leftovers;
    QVariantList m_programs;
    QVariantList m_services;
    bool m_programsAsked = false;
    bool m_servicesAsked = false;
    QVariantList m_shares;
    QVariantMap m_appStatus;
    QVariantMap m_bootLimits;
    int m_historyPoints = 0;
    QVariantMap m_snapshot;
    QVariantMap m_machine;
    QVariantMap m_settings;
    QVariantMap m_update;
    QVariantList m_journal;
    QVariantList m_history;
};
