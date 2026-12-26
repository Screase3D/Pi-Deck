#include "prefs.h"

#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QMetaProperty>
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

/// `frameRate` is `frame-rate` in the file.
QString keyOf(const char *property)
{
    QString key;
    for (const char *c = property; *c; ++c) {
        if (*c >= 'A' && *c <= 'Z') {
            key += u'-';
        }
        key += QChar::fromLatin1(*c).toLower();
    }
    return key;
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
    m_lockCut = qBound(0.0, m_lockCut, 1.0);
    m_restGlow = qBound(10, m_restGlow, 100);
    m_pictureLevel = qBound(5, m_pictureLevel, 100);
    m_saved = values();
    connect(this, &Prefs::changed, this, &Prefs::save);
}

QVariantHash Prefs::values() const
{
    QVariantHash all;
    const auto *meta = metaObject();
    for (int i = meta->propertyOffset(); i < meta->propertyCount(); ++i) {
        const auto property = meta->property(i);
        all.insert(keyOf(property.name()), property.read(this));
    }
    return all;
}

void Prefs::take(const QVariantHash &values)
{
    const auto *meta = metaObject();
    for (int i = meta->propertyOffset(); i < meta->propertyCount(); ++i) {
        const auto property = meta->property(i);
        auto value = values.value(keyOf(property.name()));
        // The file only knows text. What does not fit, for example an empty
        // list, becomes the empty value.
        value.convert(property.metaType());
        property.write(this, value);
    }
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
    for (const auto &key : {u"setup-done"_s, u"session-offered"_s, u"power-bank"_s, u"last-program"_s, u"pinned"_s, u"recent"_s, u"pane-left"_s, u"pane-right"_s, u"profile-before"_s, u"picture-level"_s}) {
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
