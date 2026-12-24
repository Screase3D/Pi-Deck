// Folders with code, and what Git says about them.
#pragma once

#include <QDateTime>
#include <QObject>
#include <QProcess>
#include <QThreadPool>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Projects : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Maps with `path`, `name`, `branch`, `changes` (files), `ahead`, `behind`,
    /// `remote` (whether there is one), `subject` and `time` of the last commit.
    /// The last used one comes first.
    Q_PROPERTY(QVariantList list READ list NOTIFY listChanged)
    Q_PROPERTY(bool looking READ looking NOTIFY lookingChanged)
    /// Where to look. Empty means the usual places.
    Q_PROPERTY(QStringList folders READ folders WRITE setFolders NOTIFY foldersChanged)
    /// Where new ones go.
    Q_PROPERTY(QString home READ home NOTIFY foldersChanged)
    /// Where it looks, whatever the setting says.
    Q_PROPERTY(QStringList places READ where NOTIFY foldersChanged)
    /// Path of the project something is being done with.
    Q_PROPERTY(QString busy READ busy NOTIFY busyChanged)
    /// Microcontrollers and adapters with a serial port: maps with `port` and
    /// `name`.
    Q_PROPERTY(QVariantList boards READ boards NOTIFY boardsChanged)
    /// Programs for the terminal that are there, such as `claude` and `picocom`.
    Q_PROPERTY(QStringList tools READ tools NOTIFY toolsChanged)

public:
    static Projects *create(QQmlEngine *, QJSEngine *);
    ~Projects() override;
    QVariantList list() const { return m_list; }
    bool looking() const { return m_looking; }
    QStringList folders() const { return m_folders; }
    void setFolders(const QStringList &folders);
    QString home() const;
    QStringList where() const;
    QString busy() const { return m_busy; }
    QVariantList boards() const { return m_boards; }
    QStringList tools() const { return m_tools; }

    Q_INVOKABLE void refresh();
    /// `pull`, `push` or `fetch`. The answer is `done` or `failed`.
    Q_INVOKABLE void sync(const QString &path, const QString &what);
    /// Gets a project from an address.
    Q_INVOKABLE void clone(const QString &address);
    Q_INVOKABLE void make(const QString &name);
    /// Looks for boards again.
    Q_INVOKABLE void lookForBoards();

    struct State
    {
        QString branch;
        int changes = 0;
        int ahead = 0;
        int behind = 0;
        bool remote = false;
    };
    /// Reads `git status --porcelain=v2 --branch`.
    static State parse(const QByteArray &status);
    /// Folders with a `.git` below these, without looking into them.
    static QStringList find(const QStringList &folders);
    /// Only what Git can fetch from, nothing that would run a program.
    static bool isAddress(const QString &address);
    /// The name of the folder it will get.
    static QString nameOf(const QString &address);

Q_SIGNALS:
    void listChanged();
    void lookingChanged();
    void foldersChanged();
    void busyChanged();
    void boardsChanged();
    void toolsChanged();
    void done(const QString &what, const QString &name, const QString &path);
    void failed(const QString &name, const QString &error);

private:
    explicit Projects(QObject *parent);
    void run(const QString &what, const QString &path, const QStringList &arguments);

    QVariantList m_list;
    QStringList m_folders;
    QVariantList m_boards;
    QString m_busy;
    bool m_looking = false;
    bool m_again = false;
    QStringList m_tools;
    QProcess m_git;
    QThreadPool m_worker;
};
