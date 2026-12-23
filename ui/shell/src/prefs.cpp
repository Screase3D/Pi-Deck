#include "prefs.h"

#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QQmlEngine>
#include <QSettings>
#include <QStandardPaths>
#include <QThreadPool>

using namespace Qt::StringLiterals;

namespace {

const auto desktopFile = u"io.github.screase3d.PiDeck.desktop"_s;
const auto autostartKey = u"autostart"_s;

QString settingsFile()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + u"/pideck/shell.ini"_s;
}

QString autostartFile()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + u"/autostart/"_s + desktopFile;
}

/// One thread keeps the writes in order and away from the interface.
QThreadPool *writer()
{
    static auto *pool = [] {
        auto *p = new QThreadPool(QCoreApplication::instance());
        p->setMaxThreadCount(1);
        return p;
    }();
    return pool;
}

/// The desktop starts what is linked in this directory.
void linkAutostart(bool wanted)
{
    const auto file = autostartFile();
    if (!wanted) {
        QFile::remove(file);
        return;
    }
    QDir().mkpath(QFileInfo(file).path());
    QFile::link(u"/usr/share/applications/"_s + desktopFile, file);
}

} // namespace

Prefs *Prefs::create(QQmlEngine *, QJSEngine *)
{
    static auto *prefs = new Prefs(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(prefs, QJSEngine::CppOwnership);
    return prefs;
}

QString Prefs::storedLanguage()
{
    return QSettings(settingsFile(), QSettings::IniFormat).value("language"_L1, u"system"_s).toString();
}

Prefs::Prefs(QObject *parent)
    : QObject(parent)
    , m_defaults(values())
{
    // Read once before the first frame, the interface needs the values for it.
    const QSettings settings(settingsFile(), QSettings::IniFormat);
    auto stored = m_defaults;
    for (auto it = stored.begin(); it != stored.end(); ++it) {
        it.value() = settings.value(it.key(), it.value());
    }
    stored[autostartKey] = QFile::exists(autostartFile());
    take(stored);
    m_powerBank = qBound(5'000, m_powerBank, 40'000);
    m_dimAfter = qBound(0, m_dimAfter, 60);
    m_edgeWidth = qBound(8, m_edgeWidth, 60);
    m_edgeLength = qBound(80, m_edgeLength, 600);
    m_backgroundCut = qBound(0.0, m_backgroundCut, 1.0);
    m_saved = values();
    connect(this, &Prefs::changed, this, &Prefs::save);
}

QVariantHash Prefs::values() const
{
    return {
        {u"accent"_s, m_accent},
        {u"language"_s, m_language},
        {u"motion"_s, m_motion},
        {u"frame-rate"_s, m_frameRate},
        {u"headline"_s, m_headline},
        {u"start-page"_s, m_startPage},
        {u"hide-pointer"_s, m_hidePointer},
        {u"edge-swipe"_s, m_edgeSwipe},
        {u"edge-handle"_s, m_edgeHandle},
        {u"edge-side"_s, m_edgeSide},
        {u"edge-place"_s, m_edgePlace},
        {u"edge-width"_s, m_edgeWidth},
        {u"edge-length"_s, m_edgeLength},
        {u"edge-way"_s, m_edgeWay},
        {u"power-button"_s, m_powerButton},
        {u"background"_s, m_background},
        {u"background-cut"_s, m_backgroundCut},
        {u"start-card"_s, m_startCard},
        {u"start-order"_s, m_startOrder},
        {u"pinned"_s, m_pinned},
        {u"recent"_s, m_recent},
        {u"dim-after"_s, m_dimAfter},
        {u"warn-outside"_s, m_warnOutside},
        {u"assistant-model"_s, m_assistantModel},
        {autostartKey, m_autostart},
        {u"setup-done"_s, m_setupDone},
        {u"session-offered"_s, m_sessionOffered},
        {u"power-bank"_s, m_powerBank},
        {u"last-program"_s, m_lastProgram},
    };
}

void Prefs::take(const QVariantHash &values)
{
    m_accent = values[u"accent"_s].toString();
    m_language = values[u"language"_s].toString();
    m_motion = values[u"motion"_s].toBool();
    m_frameRate = values[u"frame-rate"_s].toBool();
    m_headline = values[u"headline"_s].toString();
    m_startPage = values[u"start-page"_s].toString();
    m_hidePointer = values[u"hide-pointer"_s].toBool();
    m_edgeSwipe = values[u"edge-swipe"_s].toBool();
    m_edgeHandle = values[u"edge-handle"_s].toBool();
    m_edgeSide = values[u"edge-side"_s].toString();
    m_edgePlace = values[u"edge-place"_s].toString();
    m_edgeWidth = values[u"edge-width"_s].toInt();
    m_edgeLength = values[u"edge-length"_s].toInt();
    m_edgeWay = values[u"edge-way"_s].toString();
    m_powerButton = values[u"power-button"_s].toString();
    m_background = values[u"background"_s].toString();
    m_backgroundCut = values[u"background-cut"_s].toReal();
    m_startCard = values[u"start-card"_s].toBool();
    m_startOrder = values[u"start-order"_s].toString();
    m_pinned = values[u"pinned"_s].toStringList();
    m_recent = values[u"recent"_s].toStringList();
    m_dimAfter = values[u"dim-after"_s].toInt();
    m_warnOutside = values[u"warn-outside"_s].toBool();
    m_assistantModel = values[u"assistant-model"_s].toString();
    m_autostart = values[autostartKey].toBool();
    m_setupDone = values[u"setup-done"_s].toBool();
    m_sessionOffered = values[u"session-offered"_s].toBool();
    m_powerBank = values[u"power-bank"_s].toInt();
    m_lastProgram = values[u"last-program"_s].toString();
}

void Prefs::save()
{
    const auto now = values();
    QVariantHash different;
    for (auto it = now.cbegin(); it != now.cend(); ++it) {
        if (it.value() != m_saved.value(it.key())) {
            different.insert(it.key(), it.value());
        }
    }
    m_saved = now;
    if (different.isEmpty()) {
        return;
    }
    writer()->start([different] {
        QSettings settings(settingsFile(), QSettings::IniFormat);
        for (auto it = different.cbegin(); it != different.cend(); ++it) {
            if (it.key() == autostartKey) {
                linkAutostart(it.value().toBool());
            } else {
                settings.setValue(it.key(), it.value());
            }
        }
    });
}

void Prefs::reset()
{
    auto wanted = m_defaults;
    // Not a choice made on the settings page.
    for (const auto &key : {u"setup-done"_s, u"session-offered"_s, u"power-bank"_s, u"last-program"_s, u"pinned"_s, u"recent"_s}) {
        wanted[key] = values().value(key);
    }
    take(wanted);
    Q_EMIT changed();
}

void Prefs::pin(const QString &program, bool pinned)
{
    m_pinned.removeAll(program);
    if (pinned) {
        m_pinned << program;
    }
    Q_EMIT changed();
}

void Prefs::used(const QString &program)
{
    m_recent.removeAll(program);
    m_recent.prepend(program);
    m_recent = m_recent.first(qMin(m_recent.size(), 30));
    Q_EMIT changed();
}
