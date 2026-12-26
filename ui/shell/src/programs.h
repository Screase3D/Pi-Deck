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
    /// Maps with `id`, `name`, `comment`, `icon`, `game` and `kind`.
    Q_PROPERTY(QVariantList list READ list NOTIFY listChanged)
    /// What opens web pages, pictures and so on. Maps with `kind`, `chosen` (an
    /// id) and `options` (ids).
    Q_PROPERTY(QVariantList openers READ openers NOTIFY openersChanged)

public:
    static Programs *create(QQmlEngine *, QJSEngine *);
    QVariantList list() const { return m_list; }
    /// The entry a window belongs to, empty if there is none. `program` is what
    /// was started, `app` how the window calls itself.
    Q_INVOKABLE QVariantMap of(const QString &program, const QString &app) const;
    Q_INVOKABLE void start(const QString &id);
    QVariantList openers() const { return m_openers; }
    /// This program opens everything of a kind it knows from now on.
    Q_INVOKABLE void choose(const QString &kind, const QString &id);
    /// Opens a file or an address, with the usual program if none is given.
    Q_INVOKABLE void open(const QString &target, const QString &id = {});
    Q_INVOKABLE void openTerminal(const QString &directory);
    /// Runs a program with its arguments in a terminal, which stays open
    /// afterwards with `stay`.
    Q_INVOKABLE void inTerminal(const QString &directory, const QStringList &command, bool stay = false);
    /// Runs what the user has typed, as a shell would understand it.
    Q_INVOKABLE void runLine(const QString &line);
    /// Which programs can open a file, the answer is `suited`.
    Q_INVOKABLE void askSuitable(const QString &path);
    /// Looks again, also in directories that did not exist before.
    Q_INVOKABLE void refresh();

Q_SIGNALS:
    void listChanged();
    void openersChanged();
    /// Nothing is there that could open it.
    void unknown(const QString &path);
    /// Would need Wine, which is not installed.
    void windowsProgram(const QString &path);
    /// Ids, the usual program first.
    void suited(const QString &path, const QStringList &ids);
    void started(const QString &id, const QString &name);
    /// A file, with one of the programs.
    void opened(const QString &path);
    void failed(const QString &name);

private:
    explicit Programs(QObject *parent);
    void scan();
    void show(const QList<Program> &programs);
    /// Tells other programs what opens what, below the choice of the user.
    void propose(const QString &text);
    void readOpeners();
    void run(const Program &program, const QStringList &targets);
    const Program *find(const QString &id) const;

    QList<Program> m_programs;
    QVariantList m_list;
    QString m_proposal;
    QVariantList m_openers;
    QFileSystemWatcher m_watcher;
    QTimer m_delay;
};
