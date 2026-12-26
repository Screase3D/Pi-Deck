#include "tunnels.h"

#include <QTest>

using namespace Qt::StringLiterals;

namespace {

// Made up, 32 bytes each.
const auto own = u"cGktZGVjay10ZXN0LXByaXZhdGUta2V5LTAwMDAwMCE="_s;
const auto other = u"cGktZGVjay10ZXN0LXB1YmxpYy1rZXktMDAwMDAwMCE="_s;

QString file()
{
    return u"[Interface]\nPrivateKey = %1\nAddress = 192.0.2.7/24, 2001:db8::7\nDNS = 192.0.2.1, home.example\nMTU = 1420\n\n"
           "# the router\n[Peer]\nPublicKey = %2\nPresharedKey = %1\nAllowedIPs = 192.0.2.0/24\nAllowedIPs = 2001:db8::/64\n"
           "Endpoint = vpn.example:51820\nPersistentKeepalive = 25\n"_s.arg(own, other);
}

} // namespace

class TunnelsTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void readsWhatRoutersHandOut()
    {
        QVERIFY(Tunnels::isTunnel(file()));
        QVERIFY(!Tunnels::isTunnel(u"[Interface]\nName = x"_s));
        bool commands = false;
        const auto settings = Tunnels::parse(file(), u"Büro & Werkstatt"_s, &commands);
        QVERIFY(settings);
        QVERIFY(!commands);
        const auto connection = settings->value(u"connection"_s);
        QCOMPARE(connection.value(u"id"_s).toString(), u"Büro & Werkstatt"_s);
        QCOMPARE(connection.value(u"interface-name"_s).toString(), u"wg-b-ro-werksta"_s);
        QCOMPARE(connection.value(u"autoconnect"_s).toBool(), false);
        const auto tunnel = settings->value(u"wireguard"_s);
        QCOMPARE(tunnel.value(u"private-key"_s).toString(), own);
        QCOMPARE(tunnel.value(u"mtu"_s).toUInt(), 1420u);
        const auto peers = tunnel.value(u"peers"_s).value<QList<QVariantMap>>();
        QCOMPARE(peers.size(), 1);
        QCOMPARE(peers.first().value(u"allowed-ips"_s).toStringList(), (QStringList{u"192.0.2.0/24"_s, u"2001:db8::/64"_s}));
        QCOMPARE(peers.first().value(u"endpoint"_s).toString(), u"vpn.example:51820"_s);
        QCOMPARE(peers.first().value(u"persistent-keepalive"_s).toUInt(), 25u);
        const auto four = settings->value(u"ipv4"_s);
        QCOMPARE(four.value(u"method"_s).toString(), u"manual"_s);
        QCOMPARE(four.value(u"dns-data"_s).toStringList(), QStringList{u"192.0.2.1"_s});
        QCOMPARE(four.value(u"dns-search"_s).toStringList(), QStringList{u"home.example"_s});
        const auto six = settings->value(u"ipv6"_s).value(u"address-data"_s).value<QList<QVariantMap>>();
        QCOMPARE(six.first().value(u"prefix"_s).toUInt(), 128u);
    }

    void refusesWhatIsBroken()
    {
        const auto with = [](const char *from, const char *to) {
            return Tunnels::parse(file().replace(QLatin1StringView(from), QLatin1StringView(to)), u"x"_s);
        };
        QVERIFY(with("MTU = 1420", ""));
        QVERIFY(!with("MTU = 1420", "MTU = many"));
        QVERIFY(!with("192.0.2.7/24", "192.0.2.7/33"));
        QVERIFY(!with("PrivateKey = c", "PrivateKey = "));
        QVERIFY(!with("[Peer]", "[Something]"));
        QVERIFY(!with("AllowedIPs = 192.0.2.0/24", "AllowedIPs = $(reboot)"));
        QVERIFY(!Tunnels::parse({}, u"x"_s));
        QVERIFY(!Tunnels::parse(u"<html>\n</html>"_s, u"x"_s));
        // Commands are never run, only mentioned.
        bool commands = false;
        const auto settings = Tunnels::parse(file().replace(u"MTU = 1420"_s, u"PostUp = reboot"_s), u"x"_s, &commands);
        QVERIFY(settings && commands);
        for (const auto &section : *settings) {
            for (const auto &value : section) {
                QVERIFY(!value.toString().contains("reboot"_L1));
            }
        }
    }

    void followsThePlace()
    {
        const QStringList homes{u"home"_s};
        QCOMPARE(Tunnels::wanted({}, homes, u"cafe"_s, false), std::nullopt);
        QCOMPARE(Tunnels::wanted(u"t"_s, homes, {}, false), std::nullopt);
        QCOMPARE(Tunnels::wanted(u"t"_s, homes, u"cafe"_s, false), std::optional(true));
        QCOMPARE(Tunnels::wanted(u"t"_s, homes, u"cafe"_s, true), std::nullopt);
        QCOMPARE(Tunnels::wanted(u"t"_s, homes, u"home"_s, true), std::optional(false));
        QCOMPARE(Tunnels::wanted(u"t"_s, homes, u"home"_s, false), std::nullopt);
    }

    void knowsWhenItIsInsideAlready()
    {
        const QStringList networks{u"10.9.0.1/32"_s, u"192.0.2.0/24"_s, u"fd00:1::/64"_s};
        QVERIFY(Tunnels::covers(networks, u"192.0.2.175"_s));
        QVERIFY(Tunnels::covers(networks, u"fd00:1::5"_s));
        QVERIFY(!Tunnels::covers(networks, u"198.51.100.7"_s));
        QVERIFY(!Tunnels::covers(networks, {}));
        // Everything is no place.
        QVERIFY(!Tunnels::covers({u"0.0.0.0/0"_s, u"::/0"_s, u"0.0.0.0/1"_s, u"128.0.0.0/1"_s}, u"192.0.2.175"_s));
    }
};

QTEST_GUILESS_MAIN(TunnelsTest)
#include "tunnels_test.moc"
