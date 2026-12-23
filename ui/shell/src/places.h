// The usual folders of the user.
#pragma once

#include <QObject>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Places : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(QString home READ home CONSTANT)
    /// Maps with `id`, `icon` and `path`, only those that exist.
    Q_PROPERTY(QVariantList folders READ folders CONSTANT)

public:
    static Places *create(QQmlEngine *, QJSEngine *);
    QString home() const;
    QVariantList folders() const { return m_folders; }

private:
    explicit Places(QObject *parent);
    QVariantList m_folders;
};
