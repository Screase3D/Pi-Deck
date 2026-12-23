// The programs that use the most processor time or memory.
#pragma once

#include <QHash>
#include <QObject>
#include <QTimer>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>
#include <memory>

class Processes : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    /// Maps with `pid`, `started`, `name`, `cpu` in percent of all cores,
    /// `memory` in MB and `own`.
    Q_PROPERTY(QVariantList list READ list NOTIFY listChanged)
    /// Reading a few hundred files is only worth it while somebody looks.
    Q_PROPERTY(bool active READ active WRITE setActive NOTIFY activeChanged)
    Q_PROPERTY(bool byMemory READ byMemory WRITE setByMemory NOTIFY byMemoryChanged)

public:
    explicit Processes(QObject *parent = nullptr);
    QVariantList list() const { return m_list; }
    bool active() const { return m_active; }
    bool byMemory() const { return m_byMemory; }
    void setActive(bool active);
    void setByMemory(bool byMemory);
    /// Asks a program of the user to quit. `started` makes sure that the
    /// number does not belong to another one by now.
    Q_INVOKABLE bool stop(int pid, qulonglong started);

    struct Item
    {
        int pid = 0;
        quint64 started = 0;
        quint64 ticks = 0;
        QString name;
        qreal cpu = 0;
        int memory = 0;
        bool own = false;
    };
    struct Reading
    {
        quint64 total = 0;
        QHash<int, Item> items;
    };
    /// `root` is `/proc`, or a copy of it in a test.
    static Reading read(const QString &root);
    /// Fills in `cpu` from the time between two readings.
    static QList<Item> rank(const Reading &before, const Reading &now, bool byMemory, int count);

Q_SIGNALS:
    void listChanged();
    void activeChanged();
    void byMemoryChanged();

private:
    void update();

    QTimer m_timer;
    QVariantList m_list;
    std::shared_ptr<Reading> m_last = std::make_shared<Reading>();
    bool m_active = false;
    bool m_byMemory = false;
    bool m_busy = false;
};
