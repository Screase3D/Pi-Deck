// The program that plays music or a film, whichever it is.
#pragma once

#include <QDBusConnection>
#include <QObject>
#include <QTimer>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Player : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Nothing plays and nothing is paused.
    Q_PROPERTY(bool available READ available NOTIFY changed)
    Q_PROPERTY(bool playing READ playing NOTIFY changed)
    Q_PROPERTY(QString title READ title NOTIFY changed)
    Q_PROPERTY(QString artist READ artist NOTIFY changed)

public:
    static Player *create(QQmlEngine *, QJSEngine *);
    bool available() const { return !m_service.isEmpty(); }
    bool playing() const { return m_playing; }
    QString title() const { return m_title; }
    QString artist() const { return m_artist; }

    /// Looks for players, needed when somebody wants to see one.
    Q_INVOKABLE void refresh();
    Q_INVOKABLE void playPause();
    Q_INVOKABLE void next();
    Q_INVOKABLE void previous();

Q_SIGNALS:
    void changed();

private Q_SLOTS:
    void onPropertiesChanged();

private:
    explicit Player(QObject *parent);
    void order(const QString &method);
    void read(const QString &service);

    QDBusConnection m_bus = QDBusConnection::sessionBus();
    QTimer m_soon;
    QString m_service;
    bool m_playing = false;
    QString m_title;
    QString m_artist;
    int m_round = 0;
};
