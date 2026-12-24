// Everything that takes a while with files, one after the other in the
// background.
#pragma once

#include "fileops.h"

#include <QElapsedTimer>
#include <QObject>
#include <QStringList>
#include <QThreadPool>
#include <QTimer>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>
#include <atomic>
#include <memory>

class QJSEngine;
class QQmlEngine;

class Transfers : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Maps with `id`, `kind` (`copy`, `move`, `trash`, `remove`, `restore`,
    /// `unpack` or `pack`), `count`, `name` of the first file, `target`,
    /// `state` (`asking`, `waiting`, `running`, `away`, `done`, `failed` or `stopped`),
    /// `progress` from 0 to 1 or -1, `speed` in bytes per second, `rest` in
    /// seconds, `error` and `file`. The newest comes last.
    Q_PROPERTY(QVariantList jobs READ jobs NOTIFY changed)
    /// The one that runs, empty without one.
    Q_PROPERTY(QVariantMap current READ current NOTIFY changed)

public:
    static Transfers *create(QQmlEngine *, QJSEngine *);
    ~Transfers() override;
    QVariantList jobs() const;
    QVariantMap current() const;
    /// If something with the same name is there, `clashed` asks first.
    Q_INVOKABLE void copy(const QStringList &paths, const QString &directory);
    Q_INVOKABLE void move(const QStringList &paths, const QString &directory);
    Q_INVOKABLE void trash(const QStringList &paths);
    /// For good.
    Q_INVOKABLE void remove(const QStringList &paths);
    Q_INVOKABLE void restore(const QStringList &trashed);
    /// Into a directory of its own next to the archive.
    Q_INVOKABLE void unpack(const QString &archive);
    /// Into a zip file next to the first one.
    Q_INVOKABLE void pack(const QStringList &paths);
    /// The answer to `clashed`: `skip`, `replace` or `both`.
    Q_INVOKABLE void resolve(int id, const QString &answer);
    Q_INVOKABLE void stop(int id);
    /// Once more, goes on where it broke off.
    Q_INVOKABLE void retry(int id);
    /// Takes everything that is over from the list.
    Q_INVOKABLE void tidy();
    /// Small things that are done at once. Answers with `failed` if not.
    Q_INVOKABLE void rename(const QString &path, const QString &name);
    Q_INVOKABLE void makeFolder(const QString &directory, const QString &name);
    Q_INVOKABLE static bool isArchive(const QString &path);

Q_SIGNALS:
    void changed();
    void clashed(int id, const QStringList &names);
    /// Something in this directory is different now.
    void touched(const QString &directory);
    void finished(const QVariantMap &job);
    void failed(const QString &file, const QString &error);

private:
    struct Job
    {
        int id = 0;
        QString kind;
        QStringList paths;
        QString target;
        fileops::Clash clash = fileops::Clash::Skip;
        fileops::Attempt attempt;
        QString state;
        QString error;
        QString file;
        std::atomic<qint64> total = 0;
        std::atomic<qint64> done = 0;
        std::atomic_bool stop = false;
        /// Counts the attempts, a stopped one may still wait for its turn.
        std::atomic_int turn = 0;
        QElapsedTimer begun;
        /// Smoothed, in bytes per second.
        double speed = 0;
        qint64 seen = 0;
        QElapsedTimer since;
    };
    explicit Transfers(QObject *parent);
    void add(const QString &kind, const QStringList &paths, const QString &target);
    void enqueue(const std::shared_ptr<Job> &job);
    /// `paths` are those of the job, or what is left of them.
    fileops::Outcome work(Job &job, const QStringList &paths);
    /// The same, but it waits if a NAS goes away in the middle of it.
    fileops::Outcome workWithPatience(const std::shared_ptr<Job> &job);
    fileops::Outcome runTool(Job &job, const QString &program, const QStringList &arguments, const QString &directory);
    std::shared_ptr<Job> find(int id) const;
    static QVariantMap describe(const Job &job);
    void measureSpeed();
    /// Nothing has to be measured while nothing happens.
    void calm();

    QList<std::shared_ptr<Job>> m_jobs;
    QThreadPool m_worker;
    QTimer m_tick;
    int m_last = 0;
};
