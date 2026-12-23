// State of the network from NetworkManager and the switch of Bluetooth.
#pragma once

#include <QDBusConnection>
#include <QDBusMessage>
#include <QHash>
#include <QMap>
#include <QObject>
#include <QTimer>
#include <QVariantList>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>
#include <functional>

class QJSEngine;
class QQmlEngine;

/// How NetworkManager describes a connection.
using Sections = QMap<QString, QVariantMap>;
Q_DECLARE_METATYPE(Sections)

class Network : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// `wifi`, `ethernet`, `none` or empty as long as nothing is known.
    Q_PROPERTY(QString kind READ kind NOTIFY changed)
    /// Name of the Wi-Fi. Only ever shown, never stored or logged.
    Q_PROPERTY(QString name READ name NOTIFY changed)
    /// 0 to 100.
    Q_PROPERTY(int strength READ strength NOTIFY changed)
    /// In GHz, 0 if unknown.
    Q_PROPERTY(qreal band READ band NOTIFY changed)
    /// In the local network, empty without one.
    Q_PROPERTY(QString address READ address NOTIFY changed)
    Q_PROPERTY(bool wifiPresent READ wifiPresent NOTIFY changed)
    Q_PROPERTY(bool wifiOn READ wifiOn WRITE setWifiOn NOTIFY changed)
    /// Networks in reach, the strongest first. Maps with `name`, `strength`,
    /// `band`, `secured`, `known`, `active` and `usable`.
    Q_PROPERTY(QVariantList networks READ networks NOTIFY networksChanged)
    Q_PROPERTY(bool scanning READ scanning NOTIFY networksChanged)
    /// Name of the network a connection is being made to.
    Q_PROPERTY(QString connecting READ connecting NOTIFY networksChanged)
    /// The password of the current network lies in the wallet of the desktop.
    /// Without the desktop nobody could hand it out.
    Q_PROPERTY(bool keyWithDesktop READ keyWithDesktop NOTIFY networksChanged)
    Q_PROPERTY(bool bluetoothPresent READ bluetoothPresent NOTIFY changed)
    Q_PROPERTY(bool bluetoothOn READ bluetoothOn WRITE setBluetoothOn NOTIFY changed)

public:
    static Network *create(QQmlEngine *, QJSEngine *);
    QString kind() const { return m_kind; }
    QString name() const { return m_name; }
    int strength() const { return m_strength; }
    qreal band() const { return m_band; }
    QString address() const { return m_address; }
    bool wifiPresent() const { return m_wifiPresent; }
    bool wifiOn() const { return m_wifiOn; }
    bool bluetoothPresent() const { return m_bluetoothPresent; }
    bool bluetoothOn() const { return m_bluetoothOn; }
    void setWifiOn(bool on);
    void setBluetoothOn(bool on);
    Q_INVOKABLE void refresh();
    QVariantList networks() const { return m_networks; }
    bool scanning() const { return m_scanning; }
    QString connecting() const { return m_connecting; }
    bool keyWithDesktop() const { return m_keyWithDesktop; }
    /// Looks for networks.
    Q_INVOKABLE void scan();
    /// The password may be empty for an open or a known network.
    Q_INVOKABLE void connectTo(const QString &name, const QString &password);
    Q_INVOKABLE void forget(const QString &name);

Q_SIGNALS:
    void changed();
    void networksChanged();
    void joined(const QString &name);
    /// `reason` is `password`, `unreachable` or a message.
    void joinFailed(const QString &name, const QString &reason);

private:
    explicit Network(QObject *parent);
    using Handler = std::function<void(const QVariantMap &)>;
    void readAll(const QString &service, const QString &path, const QString &interface, Handler handler);
    void write(const QString &service, const QString &path, const QString &interface, const QString &property, bool on);
    void readAccessPoint(const QString &device);
    using Answer = std::function<void(const QDBusMessage &)>;
    void ask(const QString &path, const QString &interface, const QString &method, const QVariantList &arguments,
             Answer answer, Answer refusal = {});
    void readConnections();
    void readPoints();
    void addPoint(const QString &path, const QVariantMap &point);
    void showNetworks();
    void follow(const QString &active);
    void finishJoin(const QString &reason);

private Q_SLOTS:
    void onPropertiesChanged();
    void onActiveChanged(uint state, uint reason);

private:
    QDBusConnection m_bus;
    QTimer m_soon;
    QTimer m_regular;
    /// One name can belong to several access points.
    struct Point
    {
        QString path;
        QByteArray ssid;
        int strength = 0;
        qreal band = 0;
        bool secured = false;
        bool newer = false;
        bool enterprise = false;
    };
    struct Known
    {
        QString path;
        Sections settings;
    };
    QString m_device;
    QHash<QString, Point> m_points;
    QHash<QString, Known> m_known;
    QVariantList m_networks;
    QString m_connecting;
    QString m_active;
    QString m_added;
    QTimer m_patience;
    int m_open = 0;
    bool m_scanning = false;
    bool m_keyWithDesktop = false;
    QString m_address;
    QString m_kind;
    QString m_name;
    int m_strength = 0;
    qreal m_band = 0;
    bool m_wifiPresent = false;
    bool m_wifiOn = false;
    bool m_bluetoothPresent = false;
    bool m_bluetoothOn = false;
};
