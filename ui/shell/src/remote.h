// The deck in the browser of a computer or a phone. The work is done by
// `pideck-session remote`, see crates/pideck-session/src/remote.
#pragma once

#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QVariantList>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QJsonObject;
class QQmlEngine;

class Remote : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Somebody may come in.
    Q_PROPERTY(bool on READ on WRITE setOn NOTIFY changed)
    /// It is there and the address works.
    Q_PROPERTY(bool ready READ ready NOTIFY changed)
    /// What somebody types into a browser, such as `https://192.168.1.20:8476`.
    Q_PROPERTY(QString address READ address NOTIFY changed)
    /// The address with a key in it, for the code on the screen.
    Q_PROPERTY(QString link READ link NOTIFY changed)
    /// Six digits for whoever comes for the first time.
    Q_PROPERTY(QString code READ code NOTIFY changed)
    /// Seconds nobody may try because of too many wrong codes.
    Q_PROPERTY(int locked READ locked NOTIFY changed)
    /// `port`, `network` or a message, empty if everything is fine.
    Q_PROPERTY(QString fault READ fault NOTIFY changed)
    /// Who is there: maps with `name` and `kind`, `screen` or `hand`.
    Q_PROPERTY(QVariantList visitors READ visitors NOTIFY visitorsChanged)
    /// Somebody sees the screen.
    Q_PROPERTY(bool watched READ watched NOTIFY visitorsChanged)
    /// Who may come without a code: maps with `id`, `name` and `last`, seconds
    /// since 1970.
    Q_PROPERTY(QVariantList known READ known NOTIFY knownChanged)
    /// The program that shows the screen is installed.
    Q_PROPERTY(bool capable READ capable NOTIFY changed)
    /// What the page shows, see `learn` in web/app.js.
    Q_PROPERTY(QVariantMap facts READ facts WRITE setFacts NOTIFY factsChanged)
    /// Of the keyboard, the way libxkbcommon writes it.
    Q_PROPERTY(QString layout READ layout WRITE setLayout NOTIFY layoutChanged)

public:
    static Remote *create(QQmlEngine *, QJSEngine *);
    ~Remote() override;

    bool on() const { return m_on; }
    void setOn(bool on);
    bool ready() const { return m_port > 0; }
    QString address() const;
    QString link() const;
    QString code() const { return m_code; }
    int locked() const { return m_locked; }
    QString fault() const { return m_fault; }
    QVariantList visitors() const { return m_visitors; }
    bool watched() const;
    QVariantList known() const { return m_known; }
    bool capable() const { return m_capable; }
    QVariantMap facts() const { return m_facts; }
    void setFacts(const QVariantMap &facts);
    QString layout() const { return m_layout; }
    void setLayout(const QString &layout);

    /// `id` has to use a code again.
    Q_INVOKABLE void forget(const QString &id);
    /// Finds out about the address and the program again.
    Q_INVOKABLE void look();

    /// One line of what the other side says. Only public for the test.
    void take(const QByteArray &line);

Q_SIGNALS:
    void changed();
    void visitorsChanged();
    void knownChanged();
    void factsChanged();
    void layoutChanged();
    /// Somebody has come. `kind` is `screen` or `hand`.
    void arrived(const QString &name, const QString &kind);
    /// `play-pause`, `next` or `previous`.
    void media(const QString &what);
    /// Percent up or down, 0 switches the sound off or on.
    void volume(int change);
    /// `home`, `menu` or `search`.
    void go(const QString &where);
    void clip(const QString &text);
    /// The screen cannot be shown: `missing` or a message.
    void noScreen(const QString &reason);

private:
    explicit Remote(QObject *parent);
    void start();
    void stop();
    void send(const QJsonObject &order);

    QProcess m_process;
    QByteArray m_buffer;
    QTimer m_again;
    QTimer m_countdown;
    bool m_on = false;
    bool m_capable = true;
    int m_port = 0;
    int m_locked = 0;
    QString m_host;
    QString m_code;
    QString m_key;
    QString m_fault;
    QString m_layout;
    QVariantList m_visitors;
    QVariantList m_known;
    QVariantMap m_facts;
};
