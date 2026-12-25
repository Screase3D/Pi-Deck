// Where the sound goes, where it comes from and how loud each program is.
#pragma once

#include <QByteArray>
#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Mixer : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Only looks while somebody is interested.
    Q_PROPERTY(bool watching READ watching WRITE setWatching NOTIFY watchingChanged)
    Q_PROPERTY(bool available READ available NOTIFY changed)
    /// Maps with `id`, `name`, `kind`, `volume`, `muted`, `wireless` and
    /// `chosen`.
    Q_PROPERTY(QVariantList outputs READ outputs NOTIFY changed)
    Q_PROPERTY(QVariantList inputs READ inputs NOTIFY changed)
    /// Programs that make a sound, without `chosen`.
    Q_PROPERTY(QVariantList programs READ programs NOTIFY changed)

public:
    static Mixer *create(QQmlEngine *, QJSEngine *);
    bool watching() const { return m_watching; }
    void setWatching(bool watching);
    bool available() const { return m_available; }
    QVariantList outputs() const { return m_outputs; }
    QVariantList inputs() const { return m_inputs; }
    QVariantList programs() const { return m_programs; }
    /// The sound of all programs goes there from now on.
    Q_INVOKABLE void choose(int id);
    Q_INVOKABLE void setVolume(int id, qreal volume);
    Q_INVOKABLE void setMuted(int id, bool muted);
    Q_INVOKABLE void refresh();
    /// Headphones or a speaker with this name have just been connected. As soon
    /// as they can play, all sound goes there.
    Q_INVOKABLE void expect(const QString &name);

    struct Devices
    {
        QVariantList outputs;
        QVariantList inputs;
        QVariantList programs;
    };
    /// Reads what `pw-dump` has written.
    static Devices parse(const QByteArray &dump);

Q_SIGNALS:
    void changed();
    void watchingChanged();
    void moved(const QString &name);
    /// It is connected, but no sound can go there.
    void absent(const QString &name);

private:
    explicit Mixer(QObject *parent);
    void run(const QStringList &arguments);
    void next();
    void take(const Devices &devices);

    QProcess m_look;
    QProcess m_tool;
    QList<QStringList> m_wishes;
    QTimer m_regular;
    QTimer m_soon;
    bool m_watching = false;
    bool m_available = false;
    /// What was read before the last wish is not worth showing any more.
    bool m_stale = false;
    QString m_expected;
    int m_patience = 0;
    QVariantList m_outputs;
    QVariantList m_inputs;
    QVariantList m_programs;
};
