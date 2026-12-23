// A type both NetworkManager and BlueZ describe things with.
#pragma once

#include <QMap>
#include <QMetaType>
#include <QString>
#include <QVariantMap>

using Sections = QMap<QString, QVariantMap>;
Q_DECLARE_METATYPE(Sections)
