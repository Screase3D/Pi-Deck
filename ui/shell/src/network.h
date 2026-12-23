// State of the network from NetworkManager and the switch of Bluetooth.
#pragma once

#include <QDBusConnection>
#include <QObject>
#include <QTimer>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>
#include <functional>

class QJSEngine;
class QQmlEngine;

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
    Q_PROPERTY(bool wifiPresent READ wifiPresent NOTIFY changed)
    Q_PROPERTY(bool wifiOn READ wifiOn WRITE setWifiOn NOTIFY changed)
    Q_PROPERTY(bool bluetoothPresent READ bluetoothPresent NOTIFY changed)
    Q_PROPERTY(bool bluetoothOn READ bluetoothOn WRITE setBluetoothOn NOTIFY changed)

public:
    static Network *create(QQmlEngine *, QJSEngine *);
    QString kind() const { return m_kind; }
    QString name() const { return m_name; }
    int strength() const { return m_strength; }
    qreal band() const { return m_band; }
    bool wifiPresent() const { return m_wifiPresent; }
    bool wifiOn() const { return m_wifiOn; }
    bool bluetoothPresent() const { return m_bluetoothPresent; }
    bool bluetoothOn() const { return m_bluetoothOn; }
    void setWifiOn(bool on);
    void setBluetoothOn(bool on);
    Q_INVOKABLE void refresh();

Q_SIGNALS:
    void changed();

private:
    explicit Network(QObject *parent);
    using Handler = std::function<void(const QVariantMap &)>;
    void readAll(const QString &service, const QString &path, const QString &interface, Handler handler);
    void write(const QString &service, const QString &path, const QString &interface, const QString &property, bool on);
    void readAccessPoint(const QString &device);

private Q_SLOTS:
    void onPropertiesChanged();

private:
    QDBusConnection m_bus;
    QTimer m_soon;
    QTimer m_regular;
    QString m_kind;
    QString m_name;
    int m_strength = 0;
    qreal m_band = 0;
    bool m_wifiPresent = false;
    bool m_wifiOn = false;
    bool m_bluetoothPresent = false;
    bool m_bluetoothOn = false;
};
