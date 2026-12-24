#include "processes.h"

#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QPointer>
#include <QThreadPool>
#include <csignal>
#include <unistd.h>

using namespace Qt::StringLiterals;

namespace {

QByteArray content(const QString &path)
{
    QFile file(path);
    return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
}

/// Name, times and start from `/proc/<pid>/stat`. The name is in brackets and
/// may contain anything, so the rest is counted from the last one.
bool readStat(const QString &dir, Processes::Item &item)
{
    const auto text = content(dir + u"/stat"_s);
    const auto open = text.indexOf('(');
    const auto close = text.lastIndexOf(')');
    if (open < 0 || close < open) {
        return false;
    }
    const auto fields = text.sliced(close + 2).split(' ');
    if (fields.size() < 22) {
        return false;
    }
    item.name = QString::fromUtf8(text.sliced(open + 1, close - open - 1));
    item.ticks = fields[11].toULongLong() + fields[12].toULongLong();
    item.started = fields[19].toULongLong();
    item.memory = int(fields[21].toLongLong() * sysconf(_SC_PAGESIZE) / (1024 * 1024));
    return true;
}

} // namespace

Processes::Processes(QObject *parent)
    : QObject(parent)
{
    m_timer.setInterval(2000);
    connect(&m_timer, &QTimer::timeout, this, &Processes::update);
}

Processes::Reading Processes::read(const QString &root)
{
    Reading reading;
    const auto first = content(root + u"/stat"_s).split('\n').value(0).simplified().split(' ');
    // user, nice, system, idle, iowait, irq, softirq, steal
    for (qsizetype i = 1; i < qMin<qsizetype>(first.size(), 9); ++i) {
        reading.total += first[i].toULongLong();
    }
    const auto dirs = QDir(root).entryInfoList(QDir::Dirs | QDir::NoDotAndDotDot);
    for (const auto &dir : dirs) {
        bool isNumber = false;
        Item item;
        item.pid = dir.fileName().toInt(&isNumber);
        if (!isNumber || !readStat(dir.filePath(), item)) {
            continue;
        }
        item.own = dir.ownerId() == getuid();
        reading.items.insert(item.pid, item);
    }
    return reading;
}

QList<Processes::Item> Processes::rank(const Reading &before, const Reading &now, bool byMemory, int count)
{
    const qreal elapsed = now.total > before.total ? qreal(now.total - before.total) : 0;
    QList<Item> items;
    items.reserve(now.items.size());
    for (Item item : now.items) {
        const auto old = before.items.constFind(item.pid);
        if (elapsed > 0 && old != before.items.cend() && old->started == item.started && item.ticks >= old->ticks) {
            item.cpu = 100 * qreal(item.ticks - old->ticks) / elapsed;
        }
        // Kernel threads have no memory of their own.
        if (item.memory > 0) {
            items << item;
        }
    }
    const auto more = [byMemory](const Item &a, const Item &b) {
        if (byMemory ? a.memory != b.memory : !qFuzzyCompare(a.cpu + 1, b.cpu + 1)) {
            return byMemory ? a.memory > b.memory : a.cpu > b.cpu;
        }
        return a.memory != b.memory ? a.memory > b.memory : a.pid < b.pid;
    };
    std::sort(items.begin(), items.end(), more);
    return items.first(qMin<qsizetype>(count, items.size()));
}

void Processes::setActive(bool active)
{
    if (active == m_active) {
        return;
    }
    m_active = active;
    Q_EMIT activeChanged();
    if (active) {
        // The first reading only gives something to compare with.
        *m_last = {};
        update();
        QTimer::singleShot(500, this, &Processes::update);
        m_timer.start();
    } else {
        m_timer.stop();
    }
}

void Processes::setByMemory(bool byMemory)
{
    if (byMemory != m_byMemory) {
        m_byMemory = byMemory;
        Q_EMIT byMemoryChanged();
        update();
    }
}

void Processes::update()
{
    if (m_busy || !m_active) {
        return;
    }
    m_busy = true;
    QThreadPool::globalInstance()->start([self = QPointer(this), last = m_last, byMemory = m_byMemory] {
        auto now = read(u"/proc"_s);
        QVariantList list;
        const auto items = rank(*last, now, byMemory, 30);
        for (const auto &item : items) {
            list << QVariantMap{
                {u"pid"_s, item.pid},       {u"started"_s, item.started}, {u"name"_s, item.name}, {u"cpu"_s, item.cpu},
                {u"memory"_s, item.memory}, {u"own"_s, item.own},
            };
        }
        *last = std::move(now);
        QMetaObject::invokeMethod(
            qApp,
            [self, list] {
                if (self) {
                    self->m_busy = false;
                    self->m_list = list;
                    Q_EMIT self->listChanged();
                }
            },
            Qt::QueuedConnection);
    });
}

bool Processes::stop(int pid, qulonglong started)
{
    Item item;
    const auto dir = u"/proc/%1"_s.arg(pid);
    if (pid <= 1 || pid == getpid() || !readStat(dir, item) || item.started != started
        || QFileInfo(dir).ownerId() != getuid()) {
        return false;
    }
    // A paused one would not hear it.
    return ::kill(pid, SIGTERM) == 0 && ::kill(pid, SIGCONT) == 0;
}
