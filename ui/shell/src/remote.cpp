#include "remote.h"

#include "exchange.h"
#include "session.h"

#include <QCoreApplication>
#include <QDateTime>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QQmlEngine>
#include <QStandardPaths>
#include <algorithm>

using namespace Qt::StringLiterals;

Remote *Remote::create(QQmlEngine *, QJSEngine *)
{
    static auto *remote = new Remote(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(remote, QJSEngine::CppOwnership);
    return remote;
}

Remote::Remote(QObject *parent)
    : QObject(parent)
{
    m_process.setProcessChannelMode(QProcess::ForwardedErrorChannel);
    connect(&m_process, &QProcess::readyReadStandardOutput, this, [this] {
        m_buffer += m_process.readAllStandardOutput();
        for (auto end = m_buffer.indexOf('\n'); end >= 0; end = m_buffer.indexOf('\n')) {
            take(m_buffer.first(end));
            m_buffer.remove(0, end + 1);
        }
    });
    m_again.setSingleShot(true);
    m_again.setInterval(3000);
    connect(&m_again, &QTimer::timeout, this, &Remote::start);
    connect(&m_process, &QProcess::finished, this, [this] {
        const bool taken = m_fault == "port"_L1;
        m_port = 0;
        if (!m_visitors.isEmpty()) {
            m_visitors.clear();
            Q_EMIT visitorsChanged();
        }
        Q_EMIT changed();
        if (m_on) {
            // Another program may give the port back.
            m_again.start(taken ? 15'000 : 3000);
        }
    });
    m_countdown.setInterval(1000);
    connect(&m_countdown, &QTimer::timeout, this, [this] {
        m_locked = qMax(0, m_locked - 1);
        if (m_locked == 0) {
            m_countdown.stop();
        }
        Q_EMIT changed();
    });
}

Remote::~Remote()
{
    m_process.disconnect(this);
    m_process.closeWriteChannel();
    if (m_process.state() != QProcess::NotRunning && !m_process.waitForFinished(2500)) {
        m_process.kill();
        m_process.waitForFinished(500);
    }
}

void Remote::setOn(bool on)
{
    if (on == m_on) {
        return;
    }
    m_on = on;
    m_fault.clear();
    on ? start() : stop();
    Q_EMIT changed();
}

void Remote::look()
{
    const auto host = Session::isSimulated() ? u"192.0.2.10"_s : Exchange::ownAddress();
    const bool capable = Session::isSimulated() || !QStandardPaths::findExecutable(u"wayvnc"_s).isEmpty();
    if (host != m_host || capable != m_capable) {
        m_host = host;
        m_capable = capable;
        Q_EMIT changed();
    }
}

void Remote::start()
{
    if (!m_on || m_process.state() != QProcess::NotRunning) {
        return;
    }
    look();
    if (Session::isSimulated()) {
        const auto now = QDateTime::currentSecsSinceEpoch();
        take(R"({"ready":{"port":8476}})");
        take(R"({"code":{"code":"482913","key":"simulation"}})");
        take(QJsonDocument(QJsonObject{{u"known"_s, QJsonArray{QJsonObject{{u"id"_s, u"1"_s}, {u"name"_s, u"Chrome - Windows"_s}, {u"last"_s, now}},
                                                               QJsonObject{{u"id"_s, u"2"_s}, {u"name"_s, u"Chrome - Android"_s}, {u"last"_s, now - 90'000}}}}})
                 .toJson(QJsonDocument::Compact));
        return;
    }
    const auto near = QStandardPaths::findExecutable(u"pideck-session"_s, {QCoreApplication::applicationDirPath()});
    m_buffer.clear();
    m_process.start(near.isEmpty() ? u"pideck-session"_s : near, {u"remote"_s});
    if (!m_layout.isEmpty()) {
        send({{u"layout"_s, m_layout}});
    }
    send({{u"facts"_s, QJsonObject::fromVariantMap(m_facts)}});
}

void Remote::stop()
{
    m_again.stop();
    m_countdown.stop();
    m_locked = 0;
    m_port = 0;
    m_code.clear();
    m_key.clear();
    m_visitors.clear();
    // It takes that as a farewell.
    m_process.closeWriteChannel();
    Q_EMIT visitorsChanged();
}

void Remote::send(const QJsonObject &order)
{
    if (m_process.state() != QProcess::NotRunning) {
        m_process.write(QJsonDocument(order).toJson(QJsonDocument::Compact) + '\n');
    }
}

QString Remote::address() const
{
    return ready() && !m_host.isEmpty() ? u"https://%1:%2"_s.arg(m_host).arg(m_port) : QString();
}

QString Remote::link() const
{
    const auto base = address();
    return base.isEmpty() || m_key.isEmpty() ? QString() : base + u"/#k="_s + m_key;
}

bool Remote::watched() const
{
    return std::ranges::any_of(m_visitors, [](const QVariant &one) { return one.toMap().value(u"kind"_s) == u"screen"_s; });
}

void Remote::setFacts(const QVariantMap &facts)
{
    if (facts != m_facts) {
        m_facts = facts;
        send({{u"facts"_s, QJsonObject::fromVariantMap(facts)}});
        Q_EMIT factsChanged();
    }
}

void Remote::setLayout(const QString &layout)
{
    if (layout != m_layout) {
        m_layout = layout;
        send({{u"layout"_s, layout}});
        Q_EMIT layoutChanged();
    }
}

void Remote::forget(const QString &id)
{
    if (Session::isSimulated()) {
        m_known.removeIf([&id](const QVariant &one) { return one.toMap().value(u"id"_s) == id; });
        Q_EMIT knownChanged();
        return;
    }
    send({{u"forget"_s, id}});
}

void Remote::take(const QByteArray &line)
{
    if (!m_on) {
        // Said before it heard the farewell.
        return;
    }
    const auto news = QJsonDocument::fromJson(line).object();
    if (news.contains("ready"_L1)) {
        m_port = news["ready"_L1]["port"_L1].toInt();
        m_fault.clear();
        Q_EMIT changed();
    } else if (news.contains("failed"_L1)) {
        m_fault = news["failed"_L1].toString();
        Q_EMIT changed();
    } else if (news.contains("code"_L1)) {
        m_code = news["code"_L1]["code"_L1].toString();
        m_key = news["code"_L1]["key"_L1].toString();
        Q_EMIT changed();
    } else if (news.contains("locked"_L1)) {
        m_locked = news["locked"_L1].toInt();
        m_countdown.start();
        Q_EMIT changed();
    } else if (news.contains("visitors"_L1)) {
        const auto before = std::exchange(m_visitors, news["visitors"_L1].toArray().toVariantList());
        Q_EMIT visitorsChanged();
        for (const auto &one : std::as_const(m_visitors)) {
            if (!before.contains(one)) {
                const auto visitor = one.toMap();
                Q_EMIT arrived(visitor.value(u"name"_s).toString(), visitor.value(u"kind"_s).toString());
            }
        }
    } else if (news.contains("known"_L1)) {
        m_known = news["known"_L1].toArray().toVariantList();
        Q_EMIT knownChanged();
    } else if (news.contains("media"_L1)) {
        Q_EMIT media(news["media"_L1].toString());
    } else if (news.contains("volume"_L1)) {
        Q_EMIT volume(news["volume"_L1].toInt());
    } else if (news.contains("go"_L1)) {
        Q_EMIT go(news["go"_L1].toString());
    } else if (news.contains("clip"_L1)) {
        Q_EMIT clip(news["clip"_L1].toString());
    } else if (news.contains("no-screen"_L1)) {
        Q_EMIT noScreen(news["no-screen"_L1].toString());
    }
}
