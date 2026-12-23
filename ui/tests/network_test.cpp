// Works against a stand-in for NetworkManager, see tests/network.py.
#include "network.h"

#include <QSignalSpy>
#include <QTest>

using namespace Qt::StringLiterals;

class NetworkTest : public QObject
{
    Q_OBJECT

    Network *m_network = nullptr;

    QVariantMap find(const QString &name) const
    {
        const auto all = m_network->networks();
        for (const auto &one : all) {
            if (one.toMap().value(u"name"_s) == name) {
                return one.toMap();
            }
        }
        return {};
    }

private Q_SLOTS:
    void initTestCase()
    {
        m_network = Network::create(nullptr, nullptr);
        QTRY_COMPARE(m_network->kind(), u"wifi"_s);
        QTRY_COMPARE(m_network->name(), u"Home"_s);
        m_network->scan();
        QTRY_COMPARE(m_network->networks().size(), 3);
        QTRY_VERIFY(find(u"Home"_s).value(u"known"_s).toBool());
    }

    void listsWhatIsInReach()
    {
        const auto home = find(u"Home"_s);
        QVERIFY(home.value(u"active"_s).toBool() && home.value(u"secured"_s).toBool());
        QCOMPARE(home.value(u"band"_s).toDouble(), 5.0);
        // The active one first, although another one is stronger.
        QCOMPARE(m_network->networks().first().toMap(), home);
        const auto cafe = find(u"Cafe"_s);
        QVERIFY(!cafe.value(u"known"_s).toBool() && !cafe.value(u"secured"_s).toBool());
        QVERIFY(!find(u"Büro"_s).value(u"usable"_s).toBool());
        QTRY_VERIFY(m_network->keyWithDesktop());
    }

    void keepsAPasswordInTheSystem()
    {
        QSignalSpy joined(m_network, &Network::joined);
        m_network->connectTo(u"Home"_s, u"correct horse"_s);
        QCOMPARE(m_network->connecting(), u"Home"_s);
        QTRY_COMPARE(joined.size(), 1);
        QVERIFY(m_network->connecting().isEmpty());
        QTRY_VERIFY(!m_network->keyWithDesktop());
    }

    void joinsAnUnknownNetwork()
    {
        QSignalSpy joined(m_network, &Network::joined);
        m_network->connectTo(u"Cafe"_s, {});
        QTRY_COMPARE(joined.size(), 1);
        QTRY_VERIFY(find(u"Cafe"_s).value(u"known"_s).toBool());
    }

    void forgetsANetwork()
    {
        m_network->forget(u"Cafe"_s);
        QTRY_VERIFY(!find(u"Cafe"_s).value(u"known"_s).toBool());
    }
};

QTEST_GUILESS_MAIN(NetworkTest)
#include "network_test.moc"
