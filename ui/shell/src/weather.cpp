#include "weather.h"

#include "session.h"

#include <QCoreApplication>
#include <QDate>
#include <QJSEngine>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocale>
#include <QNetworkReply>
#include <QSettings>
#include <QStandardPaths>
#include <QUrlQuery>

using namespace Qt::StringLiterals;

namespace {

constexpr int minute = 60'000;
/// The service has new values every quarter of an hour.
constexpr int fresh = 25 * 60;

QString file()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + u"/pideck/weather.ini"_s;
}

QUrl address(const QString &server, std::initializer_list<std::pair<QString, QString>> items)
{
    QUrlQuery query;
    for (const auto &[key, value] : items) {
        // Commas may stay, everything else that means something may not.
        query.addQueryItem(key, QString::fromLatin1(QUrl::toPercentEncoding(value, ",")));
    }
    QUrl url(server);
    url.setQuery(query);
    return url;
}

QNetworkRequest ask(const QUrl &url)
{
    QNetworkRequest request(url);
    request.setTransferTimeout(15'000);
    return request;
}

} // namespace

Weather *Weather::create(QQmlEngine *, QJSEngine *)
{
    static auto *weather = new Weather(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(weather, QJSEngine::CppOwnership);
    return weather;
}

Weather::Weather(QObject *parent)
    : QObject(parent)
{
    m_network.setRedirectPolicy(QNetworkRequest::NoLessSafeRedirectPolicy);
    if (Session::isSimulated()) {
        m_place = {{u"name"_s, u"Kiel"_s}, {u"lat"_s, 54.32}, {u"lon"_s, 10.13}};
        m_now = {{u"temp"_s, 4.2}, {u"code"_s, 2}, {u"day"_s, true}, {u"wind"_s, 18.0}};
        const int codes[]{2, 61, 71, 3, 0, 95};
        for (int i = 0; i < 6; ++i) {
            m_days << QVariantMap{{u"date"_s, QDate::currentDate().addDays(i)}, {u"code"_s, codes[i]}, {u"high"_s, 6 - i}, {u"low"_s, 1 - i}, {u"rain"_s, i * 15}};
        }
        return;
    }
    const QSettings settings(file(), QSettings::IniFormat);
    if (const auto name = settings.value(u"name"_s).toString(); !name.isEmpty()) {
        m_place = {{u"name"_s, name}, {u"lat"_s, settings.value(u"lat"_s).toDouble()}, {u"lon"_s, settings.value(u"lon"_s).toDouble()}};
    }
    // Only while somebody looks, whoever shows it calls `refresh`.
    m_again.setSingleShot(true);
    m_again.setInterval(minute);
    connect(&m_again, &QTimer::timeout, this, &Weather::refresh);
}

QString Weather::sign(int code)
{
    if (code <= 1) {
        return u"clear"_s;
    }
    if (code == 2) {
        return u"cloudy"_s;
    }
    if (code <= 3) {
        return u"cloud"_s;
    }
    if (code <= 48) {
        return u"fog"_s;
    }
    if (code <= 67 || (code >= 80 && code <= 82)) {
        return u"rain"_s;
    }
    if (code <= 77 || code == 85 || code == 86) {
        return u"snow"_s;
    }
    return u"storm"_s;
}

Weather::Report Weather::read(const QByteArray &answer)
{
    const auto root = QJsonDocument::fromJson(answer).object();
    const auto current = root["current"_L1].toObject();
    if (!current["temperature_2m"_L1].isDouble()) {
        return {};
    }
    Report report;
    report.now = {{u"temp"_s, current["temperature_2m"_L1].toDouble()},
                  {u"code"_s, current["weather_code"_L1].toInt()},
                  {u"day"_s, current["is_day"_L1].toInt(1) != 0},
                  {u"wind"_s, current["wind_speed_10m"_L1].toDouble()}};
    const auto daily = root["daily"_L1].toObject();
    const auto dates = daily["time"_L1].toArray();
    const auto at = [&daily](QLatin1StringView name, qsizetype i) { return daily[name].toArray().at(i); };
    for (qsizetype i = 0; i < dates.size(); ++i) {
        const auto date = QDate::fromString(dates.at(i).toString(), Qt::ISODate);
        if (!date.isValid() || !at("temperature_2m_max"_L1, i).isDouble()) {
            continue;
        }
        report.days << QVariantMap{{u"date"_s, date},
                                   {u"code"_s, at("weather_code"_L1, i).toInt()},
                                   {u"high"_s, at("temperature_2m_max"_L1, i).toDouble()},
                                   {u"low"_s, at("temperature_2m_min"_L1, i).toDouble()},
                                   {u"rain"_s, at("precipitation_probability_max"_L1, i).toInt()}};
    }
    return report;
}

QVariantList Weather::readPlaces(const QByteArray &answer)
{
    QVariantList places;
    const auto results = QJsonDocument::fromJson(answer).object()["results"_L1].toArray();
    for (const auto &one : results) {
        const auto place = one.toObject();
        const auto name = place["name"_L1].toString();
        if (name.isEmpty() || !place["latitude"_L1].isDouble() || !place["longitude"_L1].isDouble()) {
            continue;
        }
        QStringList detail;
        for (const auto &part : {place["admin1"_L1].toString(), place["country"_L1].toString()}) {
            if (!part.isEmpty() && part != name) {
                detail << part;
            }
        }
        // About a kilometre, nobody needs to know more.
        const auto rough = [](double value) { return qRound(value * 100) / 100.0; };
        places << QVariantMap{{u"name"_s, name},
                              {u"detail"_s, detail.join(u", "_s)},
                              {u"lat"_s, rough(place["latitude"_L1].toDouble())},
                              {u"lon"_s, rough(place["longitude"_L1].toDouble())}};
    }
    return places;
}

void Weather::refresh()
{
    if (Session::isSimulated() || m_place.isEmpty() || m_asking
        || (!m_offline && m_asked.isValid() && m_asked.secsTo(QDateTime::currentDateTimeUtc()) < fresh)
        || (m_offline && m_again.isActive())) {
        return;
    }
    m_asking = true;
    auto *reply = m_network.get(ask(address(u"https://api.open-meteo.com/v1/forecast"_s,
                                    {{u"latitude"_s, m_place.value(u"lat"_s).toString()},
                                     {u"longitude"_s, m_place.value(u"lon"_s).toString()},
                                     {u"current"_s, u"temperature_2m,weather_code,is_day,wind_speed_10m"_s},
                                     {u"daily"_s, u"weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max"_s},
                                     {u"forecast_days"_s, u"6"_s},
                                     {u"timezone"_s, u"auto"_s}})));
    const auto place = m_place;
    connect(reply, &QNetworkReply::finished, this, [this, reply, place] {
        reply->deleteLater();
        m_asking = false;
        if (place != m_place) {
            refresh();
            return;
        }
        const auto report = reply->error() == QNetworkReply::NoError ? read(reply->readAll()) : Report();
        m_offline = report.now.isEmpty();
        if (m_offline) {
            m_again.start();
        } else {
            m_now = report.now;
            m_days = report.days;
            m_asked = QDateTime::currentDateTimeUtc();
        }
        Q_EMIT changed();
    });
}

QUrl Weather::question(const QString &name)
{
    // There is a language called "C", which only computers speak.
    const auto language = QLocale().language() == QLocale::C ? u"en"_s : QLocale().name().section(u'_', 0, 0);
    return address(u"https://geocoding-api.open-meteo.com/v1/search"_s,
                   {{u"name"_s, name}, {u"count"_s, u"8"_s}, {u"language"_s, language}, {u"format"_s, u"json"_s}});
}

void Weather::find(const QString &name)
{
    const auto wanted = name.simplified();
    if (wanted.size() < 2) {
        Q_EMIT found({}, false);
        return;
    }
    auto *reply = m_network.get(ask(question(wanted)));
    connect(reply, &QNetworkReply::finished, this, [this, reply] {
        reply->deleteLater();
        const bool ok = reply->error() == QNetworkReply::NoError;
        Q_EMIT found(ok ? readPlaces(reply->readAll()) : QVariantList(), !ok);
    });
}

void Weather::choose(const QVariantMap &place)
{
    QVariantMap wanted;
    if (!place.isEmpty()) {
        wanted = {{u"name"_s, place.value(u"name"_s)}, {u"lat"_s, place.value(u"lat"_s)}, {u"lon"_s, place.value(u"lon"_s)}};
    }
    m_place = wanted;
    m_now.clear();
    m_days.clear();
    m_asked = {};
    m_offline = false;
    m_again.stop();
    if (!Session::isSimulated()) {
        QSettings settings(file(), QSettings::IniFormat);
        settings.clear();
        for (auto it = wanted.cbegin(); it != wanted.cend(); ++it) {
            settings.setValue(it.key(), it.value());
        }
    }
    Q_EMIT placeChanged();
    Q_EMIT changed();
    refresh();
}
