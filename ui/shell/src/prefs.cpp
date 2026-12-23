#include "prefs.h"

#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QQmlEngine>
#include <QSettings>
#include <QStandardPaths>
#include <QThreadPool>
#include <QVariant>

using namespace Qt::StringLiterals;

namespace {

const auto desktopFile = u"io.github.screase3d.PiDeck.desktop"_s;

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

void save(const QString &key, const QVariant &value)
{
    writer()->start([key, value] { QSettings(settingsFile(), QSettings::IniFormat).setValue(key, value); });
}

} // namespace

Prefs *Prefs::create(QQmlEngine *, QJSEngine *)
{
    static auto *prefs = new Prefs(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(prefs, QJSEngine::CppOwnership);
    return prefs;
}

Prefs::Prefs(QObject *parent)
    : QObject(parent)
{
    // Read once before the first frame, the interface needs the values for it.
    const QSettings settings(settingsFile(), QSettings::IniFormat);
    m_accent = settings.value("accent"_L1, u"orange"_s).toString();
    m_setupDone = settings.value("setup-done"_L1, false).toBool();
    m_powerBank = qBound(5'000, settings.value("power-bank"_L1, 20'000).toInt(), 40'000);
    m_motion = settings.value("motion"_L1, true).toBool();
    m_frameRate = settings.value("frame-rate"_L1, false).toBool();
    m_lastProgram = settings.value("last-program"_L1).toString();
    m_autostart = QFile::exists(autostartFile());
}

void Prefs::setAccent(const QString &accent)
{
    if (accent != m_accent) {
        m_accent = accent;
        save(u"accent"_s, accent);
        Q_EMIT accentChanged();
    }
}

void Prefs::setSetupDone(bool done)
{
    if (done != m_setupDone) {
        m_setupDone = done;
        save(u"setup-done"_s, done);
        Q_EMIT setupDoneChanged();
    }
}

void Prefs::setPowerBank(int mAh)
{
    if (mAh != m_powerBank) {
        m_powerBank = mAh;
        save(u"power-bank"_s, mAh);
        Q_EMIT powerBankChanged();
    }
}

void Prefs::setMotion(bool motion)
{
    if (motion != m_motion) {
        m_motion = motion;
        save(u"motion"_s, motion);
        Q_EMIT motionChanged();
    }
}

void Prefs::setFrameRate(bool shown)
{
    if (shown != m_frameRate) {
        m_frameRate = shown;
        save(u"frame-rate"_s, shown);
        Q_EMIT frameRateChanged();
    }
}

void Prefs::setLastProgram(const QString &id)
{
    if (id != m_lastProgram) {
        m_lastProgram = id;
        save(u"last-program"_s, id);
        Q_EMIT lastProgramChanged();
    }
}

void Prefs::setAutostart(bool autostart)
{
    if (autostart == m_autostart) {
        return;
    }
    m_autostart = autostart;
    Q_EMIT autostartChanged();
    writer()->start([autostart] {
        const auto file = autostartFile();
        if (!autostart) {
            QFile::remove(file);
            return;
        }
        QDir().mkpath(QFileInfo(file).path());
        QFile::link(u"/usr/share/applications/"_s + desktopFile, file);
    });
}
