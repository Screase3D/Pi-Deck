// Timers, the alarm and the weather, without a network and without a sound.
#include "session.h"
#include "timers.h"
#include "weather.h"

#include <QFile>
#include <QCoreApplication>
#include <QSettings>
#include <QSignalSpy>
#include <QStandardPaths>
#include <QTest>
#include <QUrl>
#include <QUrlQuery>

using namespace Qt::StringLiterals;

class TodayTest : public QObject
{
    Q_OBJECT

    static qint64 at(const QString &text) { return QDateTime::fromString(text, Qt::ISODate).toMSecsSinceEpoch(); }
    static QVariantMap alarm(const QString &time, const QVariantList &days, bool on = true)
    {
        return {{u"on"_s, on}, {u"time"_s, time}, {u"days"_s, days}};
    }

private Q_SLOTS:
    void initTestCase()
    {
        if (!qEnvironmentVariableIsSet("PIDECK_LIVE")) {
            Session::setSimulated();
        }
    }

    /// Only by request, it needs the network.
    void theServiceAnswers()
    {
        if (!qEnvironmentVariableIsSet("PIDECK_LIVE")) {
            QSKIP("asks open-meteo.com with PIDECK_LIVE=1");
        }
        auto *weather = Weather::create(nullptr, nullptr);
        QSignalSpy found(weather, &Weather::found);
        weather->find(u"Köln"_s);
        QTRY_COMPARE_WITH_TIMEOUT(found.size(), 1, 20'000);
        const auto places = found.first().first().toList();
        QVERIFY(!places.isEmpty());
        qInfo() << places.first();
        weather->choose(places.first().toMap());
        QTRY_VERIFY_WITH_TIMEOUT(!weather->now().isEmpty(), 20'000);
        qInfo() << weather->now() << weather->days().first();
        QCOMPARE(weather->days().size(), 6);
        QCOMPARE(weather->days().first().toMap().value(u"date"_s).toDate(), QDate::currentDate());
    }

    void knowsWhenTheAlarmRings()
    {
        // A Friday.
        const auto now = at(u"2026-12-25T08:30:00"_s);
        QCOMPARE(Timers::nextRing(alarm(u"09:00"_s, {}), now), at(u"2026-12-25T09:00:00"_s));
        QCOMPARE(Timers::nextRing(alarm(u"07:00"_s, {}), now), at(u"2026-12-26T07:00:00"_s));
        // Not twice within the same minute.
        QCOMPARE(Timers::nextRing(alarm(u"08:30"_s, {}), now), at(u"2026-12-26T08:30:00"_s));
        QCOMPARE(Timers::nextRing(alarm(u"07:00"_s, {1, 2, 3, 4, 5}), now), at(u"2026-12-28T07:00:00"_s));
        QCOMPARE(Timers::nextRing(alarm(u"07:00"_s, {5}), now), at(u"2027-01-01T07:00:00"_s));
        QCOMPARE(Timers::nextRing(alarm(u"07:00"_s, {}, false), now), 0);
        QCOMPARE(Timers::nextRing(alarm(u"nonsense"_s, {}), now), 0);
    }

    void aTimerRings()
    {
        auto *timers = Timers::create(nullptr, nullptr);
        QVERIFY(timers->list().isEmpty());
        timers->start(3600, u"Bread"_s);
        timers->start(1, u"Egg"_s);
        QCOMPARE(timers->list().size(), 2);
        // The next one first.
        QCOMPARE(timers->list().first().toMap().value(u"label"_s).toString(), u"Egg"_s);
        QTRY_COMPARE(timers->ringing().value(u"label"_s).toString(), u"Egg"_s);
        QCOMPARE(timers->list().size(), 1);
        timers->hush(5);
        QVERIFY(timers->ringing().isEmpty());
        QCOMPARE(timers->list().size(), 2);
        QCOMPARE(timers->list().first().toMap().value(u"total"_s).toInt(), 300);

        const auto bread = timers->list().last().toMap();
        timers->prolong(bread.value(u"id"_s).toInt(), 60);
        QCOMPARE(timers->list().last().toMap().value(u"ends"_s).toReal() - bread.value(u"ends"_s).toReal(), 60'000);
        const auto all = timers->list();
        for (const auto &one : all) {
            timers->stop(one.toMap().value(u"id"_s).toInt());
        }
        QVERIFY(timers->list().isEmpty());
    }

    void theAlarmIsKept()
    {
        auto *timers = Timers::create(nullptr, nullptr);
        timers->setAlarm(alarm(u"06:45"_s, {1, 3}));
        QVERIFY(timers->alarmAt() > 0);
        const auto file = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + u"/pideck/timers.ini"_s;
        const QSettings settings(file, QSettings::IniFormat);
        QCOMPARE(settings.value(u"alarm-days"_s).toString(), u"13"_s);
        QCOMPARE(settings.value(u"alarm-time"_s).toString(), u"06:45"_s);
        timers->setAlarm(alarm(u"06:45"_s, {1, 3}, false));
        QCOMPARE(timers->alarmAt(), 0);
    }

    void switchesOffLater()
    {
        auto *timers = Timers::create(nullptr, nullptr);
        QSignalSpy soon(timers, &Timers::offSoon);
        QSignalSpy now(timers, &Timers::offNow);
        timers->switchOffIn(1);
        QVERIFY(timers->offAt() > 0);
        // A minute before is right away.
        QTRY_COMPARE(soon.size(), 1);
        timers->switchOffIn(0);
        QCOMPARE(timers->offAt(), 0);
        QTest::qWait(50);
        QCOMPARE(now.size(), 0);
    }

    void readsTheWeather()
    {
        const auto report = Weather::read(R"({"latitude":52.52,"longitude":13.42,"timezone":"Europe/Berlin",
            "current":{"time":"2026-12-25T09:15","interval":900,"temperature_2m":-1.4,"weather_code":71,"is_day":1,"wind_speed_10m":12.2},
            "daily":{"time":["2026-12-25","2026-12-26","nonsense"],"weather_code":[73,3,0],"temperature_2m_max":[0.4,2.0,3.0],
                     "temperature_2m_min":[-4.6,-1.0,0.0],"precipitation_probability_max":[88,null,1]}})");
        QCOMPARE(report.now.value(u"temp"_s).toDouble(), -1.4);
        QCOMPARE(Weather::sign(report.now.value(u"code"_s).toInt()), u"snow"_s);
        QCOMPARE(report.days.size(), 2);
        QCOMPARE(report.days.first().toMap().value(u"rain"_s).toInt(), 88);
        QCOMPARE(report.days.last().toMap().value(u"date"_s).toDate(), QDate(2026, 12, 26));
        QVERIFY(Weather::read("{\"error\":true,\"reason\":\"no\"}").now.isEmpty());
        QVERIFY(Weather::read("<html>").now.isEmpty());

        const QList<std::pair<int, QString>> signs{{0, u"clear"_s}, {2, u"cloudy"_s}, {3, u"cloud"_s}, {48, u"fog"_s}, {63, u"rain"_s}, {81, u"rain"_s}, {77, u"snow"_s}, {86, u"snow"_s}, {96, u"storm"_s}};
        for (const auto &[code, sign] : signs) {
            QCOMPARE(Weather::sign(code), sign);
        }
    }

    void readsPlaces()
    {
        const auto places = Weather::readPlaces(R"({"results":[
            {"id":1,"name":"Köln","latitude":50.93333,"longitude":6.95,"country":"Deutschland","admin1":"Nordrhein-Westfalen"},
            {"id":2,"name":"Berlin","latitude":52.52437,"longitude":13.41053,"country":"Deutschland","admin1":"Berlin"},
            {"id":3,"name":"Nowhere"}]})");
        QCOMPARE(places.size(), 2);
        QCOMPARE(places.first().toMap().value(u"name"_s).toString(), u"Köln"_s);
        QCOMPARE(places.first().toMap().value(u"detail"_s).toString(), u"Nordrhein-Westfalen, Deutschland"_s);
        // Rounded, so that nobody learns more than needed.
        QCOMPARE(places.first().toMap().value(u"lat"_s).toDouble(), 50.93);
        QCOMPARE(places.last().toMap().value(u"detail"_s).toString(), u"Deutschland"_s);
        QVERIFY(Weather::readPlaces("{}").isEmpty());
    }

    void asksForAnyName()
    {
        const auto url = Weather::question(u"Frankfurt (Oder) & Köln + 100 %"_s);
        QCOMPARE(QUrlQuery(url).queryItemValue(u"name"_s, QUrl::FullyDecoded), u"Frankfurt (Oder) & Köln + 100 %"_s);
        QVERIFY(url.toEncoded().contains("K%C3%B6ln"));
        QVERIFY(!url.toEncoded().contains('+'));
    }
};

int main(int argc, char *argv[])
{
    QStandardPaths::setTestModeEnabled(true);
    QFile::remove(QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + u"/pideck/timers.ini"_s);
    QCoreApplication app(argc, argv);
    TodayTest test;
    return QTest::qExec(&test, argc, argv);
}
#include "today_test.moc"
