// Types that NetworkManager, BlueZ and UDisks describe things with.
#pragma once

#include <QDBusObjectPath>
#include <QMap>
#include <QMetaType>
#include <QString>
#include <QVariantMap>

using Sections = QMap<QString, QVariantMap>;
Q_DECLARE_METATYPE(Sections)

using ManagedObjects = QMap<QDBusObjectPath, Sections>;
Q_DECLARE_METATYPE(ManagedObjects)
