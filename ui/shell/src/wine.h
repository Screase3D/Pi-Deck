// Programs for Windows. Wine itself comes from the catalogue, this prepares
// its folder and starts what belongs to it.
#pragma once

#include <QObject>
#include <QProcess>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Wine : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(bool installed READ installed NOTIFY changed)
    /// The folder with the drive C is there.
    Q_PROPERTY(bool ready READ ready NOTIFY changed)
    /// Prepares its folder or throws it away.
    Q_PROPERTY(bool busy READ busy NOTIFY changed)
    /// The drive C.
    Q_PROPERTY(QString drive READ drive CONSTANT)

public:
    static Wine *create(QQmlEngine *, QJSEngine *);
    static Wine *instance();
    ~Wine() override;
    bool installed() const { return m_installed; }
    bool ready() const { return m_ready; }
    bool busy() const { return m_busy; }
    static QString drive();

    /// By its ending: programs, installers and shortcuts.
    static bool isFor(const QString &path);
    static bool isThere();
    /// What Wine is asked to do for this file.
    static QStringList command(const QString &path);

    Q_INVOKABLE void refresh();
    /// Starts a file. The first time, the folder is prepared before.
    Q_INVOKABLE void open(const QString &path);
    /// `settings` or `uninstall`.
    Q_INVOKABLE void show(const QString &tool);
    /// Throws the folder away with everything in it.
    Q_INVOKABLE void reset();

Q_SIGNALS:
    void changed();
    void begun(const QString &name);
    /// The folder is being prepared, that takes a minute.
    void preparing();
    void failed(const QString &reason);

private:
    explicit Wine(QObject *parent);
    void prepare(const QStringList &then);
    void start(const QStringList &arguments);
    void set(bool busy);

    QProcess m_boot;
    QStringList m_next;
    bool m_installed = false;
    bool m_ready = false;
    bool m_busy = false;
};
