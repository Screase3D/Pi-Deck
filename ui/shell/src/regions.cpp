#include "regions.h"

#include <QCoreApplication>
#include <QHash>
#include <QLocale>
#include <QMap>
#include <QQmlEngine>
#include <QTimeZone>
#include <algorithm>

using namespace Qt::StringLiterals;

namespace {

/// Where most people live, for countries with more than one clock.
const QHash<QString, QString> &capitals()
{
    static const QHash<QString, QString> all{
        {u"AR"_s, u"America/Argentina/Buenos_Aires"_s}, {u"AU"_s, u"Australia/Sydney"_s}, {u"BR"_s, u"America/Sao_Paulo"_s},
        {u"CA"_s, u"America/Toronto"_s}, {u"CL"_s, u"America/Santiago"_s}, {u"CN"_s, u"Asia/Shanghai"_s},
        {u"CY"_s, u"Asia/Nicosia"_s}, {u"DE"_s, u"Europe/Berlin"_s}, {u"EC"_s, u"America/Guayaquil"_s},
        {u"ES"_s, u"Europe/Madrid"_s}, {u"ID"_s, u"Asia/Jakarta"_s}, {u"KZ"_s, u"Asia/Almaty"_s},
        {u"MX"_s, u"America/Mexico_City"_s}, {u"NZ"_s, u"Pacific/Auckland"_s}, {u"PT"_s, u"Europe/Lisbon"_s},
        {u"RU"_s, u"Europe/Moscow"_s}, {u"UA"_s, u"Europe/Kyiv"_s}, {u"US"_s, u"America/New_York"_s},
    };
    return all;
}

/// Keyboards that are not called like their country.
const QHash<QString, QString> &keyboards()
{
    static const QHash<QString, QString> all{
        {u"AR"_s, u"latam"_s}, {u"AU"_s, u"us"_s}, {u"CL"_s, u"latam"_s}, {u"CO"_s, u"latam"_s}, {u"EC"_s, u"latam"_s},
        {u"HK"_s, u"us"_s}, {u"IE"_s, u"ie"_s}, {u"IN"_s, u"us"_s}, {u"LI"_s, u"ch"_s}, {u"LU"_s, u"ch"_s},
        {u"MX"_s, u"latam"_s}, {u"NL"_s, u"us/altgr-intl"_s}, {u"NZ"_s, u"us"_s}, {u"PE"_s, u"latam"_s},
        {u"SG"_s, u"us"_s}, {u"UY"_s, u"latam"_s}, {u"ZA"_s, u"za"_s},
    };
    return all;
}

/// Without a layout of their own, people there use the American one.
constexpr QLatin1StringView layouts[]{
    "at"_L1, "be"_L1, "bg"_L1, "br"_L1, "ca"_L1, "ch"_L1, "cz"_L1, "de"_L1, "dk"_L1, "ee"_L1, "es"_L1, "fi"_L1, "fr"_L1, "gb"_L1,
    "gr"_L1, "hr"_L1, "hu"_L1, "is"_L1, "it"_L1, "jp"_L1, "kr"_L1, "lt"_L1, "lv"_L1, "no"_L1, "pl"_L1, "pt"_L1, "ro"_L1, "rs"_L1,
    "ru"_L1, "se"_L1, "si"_L1, "sk"_L1, "tr"_L1, "ua"_L1, "us"_L1,
};

/// The language most people speak there. Qt would begin with the first one in
/// its list, which is Cornish for Great Britain.
const QMap<QString, QLocale::Language> &languages()
{
    using L = QLocale;
    static const QMap<QString, QLocale::Language> all{
        {u"AR"_s, L::Spanish}, {u"AT"_s, L::German}, {u"AU"_s, L::English}, {u"BE"_s, L::Dutch}, {u"BG"_s, L::Bulgarian},
        {u"BR"_s, L::Portuguese}, {u"CA"_s, L::English}, {u"CH"_s, L::German}, {u"CL"_s, L::Spanish}, {u"CN"_s, L::Chinese},
        {u"CO"_s, L::Spanish}, {u"CY"_s, L::Greek}, {u"CZ"_s, L::Czech}, {u"DE"_s, L::German}, {u"DK"_s, L::Danish},
        {u"EE"_s, L::Estonian}, {u"ES"_s, L::Spanish}, {u"FI"_s, L::Finnish}, {u"FR"_s, L::French}, {u"GB"_s, L::English},
        {u"GR"_s, L::Greek}, {u"HR"_s, L::Croatian}, {u"HU"_s, L::Hungarian}, {u"IE"_s, L::English}, {u"IL"_s, L::Hebrew},
        {u"IN"_s, L::English}, {u"IS"_s, L::Icelandic}, {u"IT"_s, L::Italian}, {u"JP"_s, L::Japanese}, {u"KR"_s, L::Korean},
        {u"LI"_s, L::German}, {u"LT"_s, L::Lithuanian}, {u"LU"_s, L::German}, {u"LV"_s, L::Latvian}, {u"MX"_s, L::Spanish},
        {u"NL"_s, L::Dutch}, {u"NO"_s, L::NorwegianBokmal}, {u"NZ"_s, L::English}, {u"PE"_s, L::Spanish}, {u"PL"_s, L::Polish},
        {u"PT"_s, L::Portuguese}, {u"RO"_s, L::Romanian}, {u"RS"_s, L::Serbian}, {u"RU"_s, L::Russian}, {u"SE"_s, L::Swedish},
        {u"SG"_s, L::English}, {u"SI"_s, L::Slovenian}, {u"SK"_s, L::Slovak}, {u"TR"_s, L::Turkish}, {u"TW"_s, L::Chinese},
        {u"UA"_s, L::Ukrainian}, {u"US"_s, L::English}, {u"UY"_s, L::Spanish}, {u"ZA"_s, L::English},
    };
    return all;
}

QLocale localeOf(const QString &code)
{
    return QLocale(languages().value(code, QLocale::English), QLocale::codeToTerritory(code));
}

} // namespace

Regions *Regions::create(QQmlEngine *, QJSEngine *)
{
    static auto *regions = new Regions(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(regions, QJSEngine::CppOwnership);
    return regions;
}

QVariantList Regions::all()
{
    if (!m_all.isEmpty()) {
        return m_all;
    }
    QList<std::pair<QString, QString>> found;
    for (auto it = languages().cbegin(); it != languages().cend(); ++it) {
        found << std::pair(it.key(), countryName(it.key()));
    }
    std::ranges::sort(found, [](const auto &a, const auto &b) { return a.second.localeAwareCompare(b.second) < 0; });
    for (const auto &[code, name] : std::as_const(found)) {
        m_all << QVariantMap{{u"code"_s, code}, {u"name"_s, name}};
    }
    return m_all;
}

QString Regions::countryName(const QString &code)
{
    // One that is not in the list was set by somebody else.
    return languages().contains(code) ? localeOf(code).nativeTerritoryName() : code;
}

QString Regions::languageName(const QString &locale)
{
    const auto name = locale.section(u'.', 0, 0);
    const QLocale found(name);
    if (found.language() == QLocale::C || found.nativeLanguageName().isEmpty()) {
        return name;
    }
    auto language = found.nativeLanguageName();
    // Some add the country by themselves.
    language = QLocale::languageToString(found.language()) == "German"_L1 ? u"Deutsch"_s
        : found.language() == QLocale::English                            ? u"English"_s
                                                                           : language;
    language[0] = language[0].toUpper();
    return language + u" ("_s + found.nativeTerritoryName() + u')';
}

QVariantMap Regions::of(const QString &code)
{
    if (!languages().contains(code)) {
        return {};
    }
    auto zone = capitals().value(code);
    if (zone.isEmpty()) {
        const auto zones = QTimeZone::availableTimeZoneIds(QLocale::codeToTerritory(code));
        zone = zones.isEmpty() ? u"Etc/UTC"_s : QString::fromLatin1(zones.first());
    }
    auto keyboard = keyboards().value(code);
    if (keyboard.isEmpty()) {
        const auto own = code.toLower();
        keyboard = std::ranges::any_of(layouts, [&own](auto one) { return own == one; }) ? own : u"us"_s;
    }
    // Without the script some of them have in their name.
    const auto name = QLocale::languageToCode(languages().value(code)) + u'_' + code;
    return {{u"country"_s, code},
            {u"language"_s, name + u".UTF-8"_s},
            {u"timezone"_s, zone},
            {u"keyboard"_s, keyboard}};
}
