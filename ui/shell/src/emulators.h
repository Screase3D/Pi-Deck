// Fits emulators to the deck and fetches what they lack.
#pragma once

#include "cores.h"

#include <QNetworkAccessManager>
#include <QObject>
#include <QPointer>
#include <QThreadPool>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QNetworkReply;
class QQmlEngine;

class Emulators : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// The installed ones that can be fitted. Maps with `id`, `name` and
    /// `state`, which is `new` before it has run for the first time, `usual` or
    /// `fitted`.
    Q_PROPERTY(QVariantList list READ list NOTIFY listChanged)
    /// Id of the console a core is being fetched for.
    Q_PROPERTY(QString fetching READ fetching NOTIFY fetchingChanged)

public:
    static Emulators *create(QQmlEngine *, QJSEngine *);
    ~Emulators() override;
    QVariantList list() const { return m_list; }
    QString fetching() const { return m_fetching; }

    Q_INVOKABLE void refresh();
    /// Writes settings that suit the deck, or brings back what was there.
    Q_INVOKABLE void fit(const QString &id, bool on);
    /// RetroArch is there, and its server has cores for this console.
    Q_INVOKABLE bool canFetch(const QString &console) const;
    /// Gets the best core for a console.
    Q_INVOKABLE void fetch(const QString &console);
    Q_INVOKABLE void stop();

    struct Emulator
    {
        QString id;
        QString name;
        QStringList commands;
        QString flatpak;
        /// Below the folder for settings.
        QString file;
        settings::Style style;
        QList<settings::Wish> wishes;
    };
    static const QList<Emulator> &known();

Q_SIGNALS:
    void listChanged();
    void fetchingChanged();
    /// `reason` is empty, `running` or `failed`.
    void fitted(const QString &name, bool on, const QString &reason);
    /// `system` is the id of the console, a name that QML keeps for itself.
    void fetched(const QString &system);
    /// `reason` is `missing`, `broken`, `disk` or `offline`.
    void fetchFailed(const QString &system, const QString &reason);

private:
    explicit Emulators(QObject *parent);
    void tryNext();
    void finish(const QString &reason);
    void keep(const QByteArray &archive, const QString &core);
    static QString fileOf(const Emulator &emulator);
    static QString memoryOf(const Emulator &emulator);

    QVariantList m_list;
    QString m_fetching;
    /// Cores that are left to try.
    QStringList m_cores;
    QString m_folder;
    QNetworkAccessManager m_network;
    QPointer<QNetworkReply> m_reply;
    QThreadPool m_worker;
};
