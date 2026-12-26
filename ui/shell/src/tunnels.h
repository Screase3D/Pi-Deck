// Tunnels into other networks, above all WireGuard, through NetworkManager.
#pragma once

#include "sections.h"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QObject>
#include <QStringList>
#include <QThreadPool>
#include <QTimer>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>
#include <functional>
#include <optional>

class QJSEngine;
class QQmlEngine;

class Tunnels : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Maps with `id`, `name`, `wireguard`, `on` and `busy`.
    Q_PROPERTY(QVariantList list READ list NOTIFY listChanged)
    Q_PROPERTY(bool on READ on NOTIFY listChanged)
    /// The network the deck is in right now, the one below all tunnels. Only an
    /// id, so that no name of a network has to be kept.
    Q_PROPERTY(QString place READ place NOTIFY placeChanged)
    /// Only ever shown.
    Q_PROPERTY(QString placeName READ placeName NOTIFY placeChanged)
    /// Id of the tunnel that is switched on by itself in foreign networks.
    Q_PROPERTY(QString away READ away WRITE setAway NOTIFY rulesChanged)
    /// Ids of the networks where it is not needed.
    Q_PROPERTY(QStringList homes READ homes WRITE setHomes NOTIFY rulesChanged)
    /// Files with a tunnel in the usual places, maps with `path` and `name`.
    Q_PROPERTY(QVariantList files READ files NOTIFY filesChanged)

public:
    static Tunnels *create(QQmlEngine *, QJSEngine *);
    ~Tunnels() override;
    QVariantList list() const { return m_list; }
    bool on() const;
    QString place() const { return m_place; }
    QString placeName() const { return m_placeName; }
    QString away() const { return m_away; }
    void setAway(const QString &id);
    QStringList homes() const { return m_homes; }
    void setHomes(const QStringList &ids);
    QVariantList files() const { return m_files; }

    Q_INVOKABLE void refresh();
    Q_INVOKABLE void set(const QString &id, bool on);
    Q_INVOKABLE void remove(const QString &id);
    /// Looks for files in the downloads, the documents and on drives.
    Q_INVOKABLE void look(const QStringList &folders);
    /// Adds the tunnel that a file describes.
    Q_INVOKABLE void addFile(const QString &path);
    /// The same with its text. `name` is what it will be called.
    Q_INVOKABLE void addText(const QString &text, const QString &name);
    /// Whether this could be one.
    Q_INVOKABLE static bool isTunnel(const QString &text);
    /// Deletes a file that has been added, it holds the secret key.
    Q_INVOKABLE void dropFile(const QString &path);

    /// The settings of NetworkManager for a file as `wg-quick` reads it. Nothing
    /// if it is not one. `commands` tells about lines that would have run
    /// something, they are left out.
    static std::optional<Sections> parse(const QString &text, const QString &name, bool *commands = nullptr);
    /// What the rules want in this place. Nothing if they leave it alone.
    static std::optional<bool> wanted(const QString &away, const QStringList &homes, const QString &place, bool on);
    /// Whether the deck already is in one of the networks a tunnel leads to.
    /// What leads everywhere says nothing about that.
    static bool covers(const QStringList &networks, const QString &own);

Q_SIGNALS:
    void listChanged();
    void placeChanged();
    void rulesChanged();
    void filesChanged();
    /// `path` is empty for a text.
    void added(const QString &name, const QString &path, bool commands);
    /// `reason` is `text` for something that is no tunnel, or a message.
    void failed(const QString &name, const QString &reason);
    /// The rules have switched it.
    void switched(const QString &name, bool on);

private:
    explicit Tunnels(QObject *parent);
    using Answer = std::function<void(const QDBusMessage &)>;
    void ask(const QString &path, const QString &interface, const QString &method, const QVariantList &arguments,
             Answer answer, Answer refusal = {});
    void add(const QString &text, const QString &name, const QString &path);
    void take(const QVariantMap &state);
    void show();
    void follow();
    QVariantMap find(const QString &id) const;

private Q_SLOTS:
    void onChanged();

private:
    struct Tunnel
    {
        QString id;
        QString name;
        QString path;
        bool wireguard = false;
        /// What it leads to.
        QStringList networks;
        /// A direct way to the same network goes first.
        bool modest = false;
    };
    struct Active
    {
        QString id;
        QString name;
        QString type;
        QString path;
        uint state = 0;
        bool usual = false;
    };
    void activate(const Tunnel &tunnel);
    QDBusConnection m_bus;
    QTimer m_soon;
    QList<Tunnel> m_known;
    QList<Active> m_active;
    /// Answers that belong to an older question are dropped.
    int m_round = 0;
    QVariantList m_list;
    QVariantList m_files;
    QString m_place;
    QString m_placeName;
    /// A page to log in is in the way.
    bool m_portal = false;
    QString m_away;
    QStringList m_homes;
    /// The place the rules were applied to last. By hand it can be different
    /// until the next one.
    QString m_followed;
    /// How often it has waited for an address in this place.
    int m_patience = 0;
    QThreadPool m_worker;
};
