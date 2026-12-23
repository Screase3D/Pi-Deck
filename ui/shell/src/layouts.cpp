#include "layouts.h"

#include <QCoreApplication>
#include <QFile>
#include <QHash>
#include <QQmlEngine>
#include <QThreadPool>
#include <algorithm>
#include <libintl.h>
#include <utility>

using namespace Qt::StringLiterals;

namespace {

/// The package with the layouts brings translations of their names.
QString translated(const QString &name)
{
    return QString::fromUtf8(dgettext("xkeyboard-config", name.toUtf8().constData()));
}

} // namespace

Layouts *Layouts::create(QQmlEngine *, QJSEngine *)
{
    static auto *layouts = new Layouts(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(layouts, QJSEngine::CppOwnership);
    return layouts;
}

Layouts::Layouts(QObject *parent)
    : QObject(parent)
{
    bind_textdomain_codeset("xkeyboard-config", "UTF-8");
}

void Layouts::load()
{
    if (std::exchange(m_asked, true)) {
        return;
    }
    QThreadPool::globalInstance()->start([this] {
        QFile file(u"/usr/share/X11/xkb/rules/evdev.lst"_s);
        const auto all = file.open(QIODevice::ReadOnly) ? parse(QString::fromUtf8(file.readAll())) : QVariantList();
        QMetaObject::invokeMethod(this, [this, all] {
            m_all = all;
            Q_EMIT changed();
        });
    });
}

QVariantList Layouts::parse(const QString &text)
{
    QList<std::pair<QString, QString>> layouts;
    QHash<QString, QVariantList> variants;
    QString section;
    for (const auto &raw : text.split(u'\n')) {
        if (raw.startsWith(u'!')) {
            section = raw.sliced(1).trimmed();
            continue;
        }
        const auto line = raw.simplified();
        const auto id = line.section(u' ', 0, 0);
        const auto rest = line.section(u' ', 1);
        if (id.isEmpty() || rest.isEmpty()) {
            continue;
        }
        if (section == "layout"_L1 && id != "custom"_L1) {
            layouts << std::pair(id, translated(rest));
        } else if (section == "variant"_L1) {
            // `nodeadkeys de: German (no dead keys)`
            variants[rest.section(u": "_s, 0, 0)]
                << QVariantMap{{u"id"_s, id}, {u"name"_s, translated(rest.section(u": "_s, 1))}};
        }
    }
    std::ranges::sort(layouts, [](const auto &a, const auto &b) { return a.second.localeAwareCompare(b.second) < 0; });
    QVariantList all;
    for (const auto &[id, name] : std::as_const(layouts)) {
        all << QVariantMap{{u"id"_s, id}, {u"name"_s, name}, {u"variants"_s, variants.value(id)}};
    }
    return all;
}
