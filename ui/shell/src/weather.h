// The weather for a place the user has chosen, from open-meteo.com. Without a
// place nothing is asked, and the server only learns roughly where it is.
#pragma once

#include <QDateTime>
#include <QNetworkAccessManager>
#include <QObject>
#include <QTimer>
#include <QUrl>
#include <QVariantList>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Weather : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// `name`, `lat` and `lon`, empty without one.
    Q_PROPERTY(QVariantMap place READ place NOTIFY placeChanged)
    /// `temp`, `code` (see `sign`), `day` and `wind`, empty until it is known.
    Q_PROPERTY(QVariantMap now READ now NOTIFY changed)
    /// Maps with `date`, `code`, `high`, `low` and `rain` in percent, today
    /// first.
    Q_PROPERTY(QVariantList days READ days NOTIFY changed)
    /// The last attempt did not work.
    Q_PROPERTY(bool offline READ offline NOTIFY changed)

public:
    static Weather *create(QQmlEngine *, QJSEngine *);
    QVariantMap place() const { return m_place; }
    QVariantMap now() const { return m_now; }
    QVariantList days() const { return m_days; }
    bool offline() const { return m_offline; }

    /// Asks again if what is known has become old.
    Q_INVOKABLE void refresh();
    /// The answer is `found`.
    Q_INVOKABLE void find(const QString &name);
    /// One of those that were found, or an empty map for no weather.
    Q_INVOKABLE void choose(const QVariantMap &place);
    /// `clear`, `cloudy`, `cloud`, `fog`, `rain`, `snow` or `storm` for a code
    /// of the World Meteorological Organization.
    Q_INVOKABLE static QString sign(int code);

    struct Report
    {
        QVariantMap now;
        QVariantList days;
    };
    static Report read(const QByteArray &answer);
    static QVariantList readPlaces(const QByteArray &answer);
    /// The address that knows places with this name.
    static QUrl question(const QString &name);

Q_SIGNALS:
    void placeChanged();
    void changed();
    /// Maps like `place`, with `detail` as well.
    void found(const QVariantList &places, bool offline);

private:
    explicit Weather(QObject *parent);

    QVariantMap m_place;
    QVariantMap m_now;
    QVariantList m_days;
    bool m_offline = false;
    bool m_asking = false;
    QDateTime m_asked;
    QTimer m_again;
    QNetworkAccessManager m_network;
};
