// The installed programs for the interface.
#pragma once

#include "launcher.h"

#include <QFileSystemWatcher>
#include <QObject>
#include <QTimer>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Programs : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Maps with `id`, `name`, `comment`, `icon` and `game`.
    Q_PROPERTY(QVariantList list READ list NOTIFY listChanged)

public:
    static Programs *create(QQmlEngine *, QJSEngine *);
    QVariantList list() const { return m_list; }
    Q_INVOKABLE void start(const QString &id);
    /// Looks again, also in directories that did not exist before.
    Q_INVOKABLE void refresh();

Q_SIGNALS:
    void listChanged();
    void started(const QString &name);
    void failed(const QString &name);

private:
    explicit Programs(QObject *parent);
    void scan();
    void show(const QList<Program> &programs);

    QList<Program> m_programs;
    QVariantList m_list;
    QFileSystemWatcher m_watcher;
    QTimer m_delay;
};
