#include "finder.h"

#include "session.h"

#include <QCoreApplication>
#include <QDateTime>
#include <QDir>
#include <QDirIterator>
#include <QFile>
#include <QFileInfo>
#include <QHash>
#include <QLocale>
#include <QPointer>
#include <QQmlEngine>
#include <QRegularExpression>
#include <QSet>
#include <QStandardPaths>
#include <QUrl>
#include <QXmlStreamReader>
#include <algorithm>
#include <cmath>

using namespace Qt::StringLiterals;

namespace {

/// Reads sums from left to right, one rule per line of precedence.
class Sum
{
public:
    explicit Sum(const QString &text)
        : m_text(text)
    {
    }

    /// A number alone is nothing to work out, unless `alone` allows it.
    std::optional<double> solve(bool alone = false)
    {
        const auto value = add();
        skip();
        return m_good && m_at == m_text.size() && (alone || m_signs > 0) && std::isfinite(value) ? std::optional(value) : std::nullopt;
    }

private:
    void skip()
    {
        while (m_at < m_text.size() && m_text[m_at].isSpace()) {
            ++m_at;
        }
    }
    bool take(const QString &signs)
    {
        skip();
        if (m_at < m_text.size() && signs.contains(m_text[m_at])) {
            ++m_at;
            return true;
        }
        return false;
    }
    double add()
    {
        double value = times();
        while (m_good) {
            if (take(u"+"_s)) {
                value += times();
            } else if (take(u"-−"_s)) {
                value -= times();
            } else {
                break;
            }
            ++m_signs;
        }
        return value;
    }
    double times()
    {
        double value = power();
        while (m_good) {
            if (take(u"*×·"_s)) {
                value *= power();
            } else if (take(u"/÷:"_s)) {
                value /= power();
            } else if (take(u"%"_s)) {
                value = std::fmod(value, power());
            } else {
                break;
            }
            ++m_signs;
        }
        return value;
    }
    double power()
    {
        const double value = one();
        if (take(u"^"_s)) {
            ++m_signs;
            return std::pow(value, power());
        }
        return value;
    }
    double one()
    {
        if (++m_depth > 60) {
            m_good = false;
        }
        double value = 0;
        if (!m_good) {
        } else if (take(u"-−"_s)) {
            value = -power();
        } else if (take(u"("_s)) {
            value = add();
            m_good = m_good && take(u")"_s);
        } else {
            value = number();
        }
        --m_depth;
        return value;
    }
    double number()
    {
        skip();
        const auto begin = m_at;
        while (m_at < m_text.size() && (m_text[m_at].isDigit() || m_text[m_at] == u'.' || m_text[m_at] == u',')) {
            ++m_at;
        }
        auto digits = m_text.mid(begin, m_at - begin);
        // Both ways of writing a comma, but no thousands.
        digits.replace(u',', u'.');
        bool good = false;
        const double value = digits.toDouble(&good);
        m_good = m_good && good;
        return value;
    }

    QString m_text;
    qsizetype m_at = 0;
    int m_signs = 0;
    int m_depth = 0;
    bool m_good = true;
};

struct Unit {
    /// What is measured. Only the same can be converted.
    char kind;
    double factor;
    double offset = 0;
    QString shown;
};

/// Everything in metres, kilograms, litres, seconds, bytes and so on.
const QHash<QString, Unit> &units()
{
    static const auto all = [] {
        QHash<QString, Unit> known;
        const auto add = [&known](char kind, double factor, const QString &names, double offset = 0) {
            const auto list = names.split(u' ');
            for (const auto &name : list) {
                known.insert(name.toCaseFolded(), {kind, factor, offset, list.first()});
            }
        };
        add('l', 1, u"m meter metre meters metres"_s);
        add('l', 1e-6, u"µm um mikrometer micrometer"_s);
        add('l', 1e-3, u"mm millimeter"_s);
        add('l', 1e-2, u"cm zentimeter centimeter"_s);
        add('l', 1e3, u"km kilometer"_s);
        add('l', 0.0254, u"in zoll inch inches \""_s);
        add('l', 0.0254e-3, u"mil thou"_s);
        add('l', 0.3048, u"ft fuß fuss foot feet"_s);
        add('l', 0.9144, u"yd yard yards"_s);
        add('l', 1609.344, u"mi meile meilen mile miles"_s);
        add('w', 1, u"kg kilo kilogramm kilogram"_s);
        add('w', 1e-3, u"g gramm gram"_s);
        add('w', 1e-6, u"mg milligramm"_s);
        add('w', 1e3, u"t tonne tonnen"_s);
        add('w', 0.45359237, u"lb lbs pfund pound pounds"_s);
        add('w', 0.028349523125, u"oz unze unzen ounce ounces"_s);
        add('v', 1, u"l liter litre"_s);
        add('v', 1e-3, u"ml milliliter"_s);
        add('v', 1e-2, u"cl"_s);
        add('v', 3.785411784, u"gal gallone gallonen gallon gallons"_s);
        add('v', 0.2365882365, u"cup cups tasse tassen"_s);
        add('t', 1, u"°C c celsius"_s, 273.15);
        add('t', 5.0 / 9, u"°F f fahrenheit"_s, 459.67);
        add('t', 1, u"K kelvin"_s);
        add('s', 1, u"s sek sec sekunde sekunden second seconds"_s);
        add('s', 1e-3, u"ms"_s);
        add('s', 60, u"min minute minuten minutes"_s);
        add('s', 3600, u"h std stunde stunden hour hours"_s);
        add('s', 86400, u"d tag tage tagen day days"_s);
        add('s', 604800, u"wk woche wochen week weeks"_s);
        add('g', 1, u"m/s"_s);
        add('g', 1 / 3.6, u"km/h kmh"_s);
        add('g', 0.44704, u"mph"_s);
        add('g', 1852 / 3600.0, u"kn knoten knots"_s);
        // Two ways to count, and both are common.
        add('b', 1, u"B byte bytes"_s);
        add('b', 0.125, u"bit bits"_s);
        add('b', 1e3, u"kB"_s);
        add('b', 1e6, u"MB"_s);
        add('b', 1e9, u"GB"_s);
        add('b', 1e12, u"TB"_s);
        add('b', 1024, u"KiB"_s);
        add('b', 1048576, u"MiB"_s);
        add('b', 1073741824, u"GiB"_s);
        add('b', 1099511627776, u"TiB"_s);
        add('e', 1, u"J joule"_s);
        add('e', 1e3, u"kJ"_s);
        add('e', 3600, u"Wh"_s);
        add('e', 3.6e6, u"kWh"_s);
        add('e', 4184, u"kcal kalorien calories"_s);
        add('p', 1, u"Pa pascal"_s);
        add('p', 1e5, u"bar"_s);
        add('p', 6894.757293168, u"psi"_s);
        return known;
    }();
    return all;
}

QString written(double value, int digits)
{
    auto locale = QLocale();
    locale.setNumberOptions(QLocale::OmitGroupSeparator);
    return locale.toString(value, 'g', digits);
}

/// "10 zoll in cm" or "72 f in c", empty if it is something else.
QString converted(const QString &text)
{
    static const QRegularExpression form(uR"(^(.*?[\d.)])\s*([^\s\d.,()]\S*)\s+(?:in|to|nach|zu|as|als)\s+(\S+)$)"_s,
                                         QRegularExpression::CaseInsensitiveOption);
    const auto parts = form.match(text.trimmed());
    if (!parts.hasMatch()) {
        return {};
    }
    const auto from = units().constFind(parts.captured(2).toCaseFolded());
    const auto to = units().constFind(parts.captured(3).toCaseFolded());
    const auto amount = Sum(parts.captured(1)).solve(true);
    if (!amount || from == units().cend() || to == units().cend() || from->kind != to->kind) {
        return {};
    }
    const double value = (*amount + from->offset) * from->factor / to->factor - to->offset;
    return written(std::abs(value) < 1e-12 ? 0 : value, 7) + u' ' + to->shown;
}

/// "255 in hex", "0xff" or "0b1010 in dec", empty if it is something else.
QString counted(const QString &text)
{
    static const QRegularExpression form(uR"(^(0x[0-9a-f]+|0b[01]+|\d+)(?:\s+(?:in|to|nach|zu|as|als)\s+(hex|bin|dec|dez))?$)"_s,
                                         QRegularExpression::CaseInsensitiveOption);
    const auto parts = form.match(text.trimmed());
    const auto from = parts.captured(1).toLower();
    const auto to = parts.captured(2).toLower();
    const bool plain = !from.startsWith("0x"_L1) && !from.startsWith("0b"_L1);
    // A number alone needs no answer.
    if (!parts.hasMatch() || (plain && to.isEmpty())) {
        return {};
    }
    bool good = false;
    const auto value = plain ? from.toULongLong(&good) : from.sliced(2).toULongLong(&good, from[1] == u'x' ? 16 : 2);
    if (!good) {
        return {};
    }
    return to == "hex"_L1 ? u"0x"_s + QString::number(value, 16).toUpper() : to == "bin"_L1 ? u"0b"_s + QString::number(value, 2) : QString::number(value);
}

QVariantMap about(const QString &path, bool folder)
{
    const auto home = QDir::homePath();
    auto place = QFileInfo(path).path();
    if (place.startsWith(home)) {
        place = u'~' + place.sliced(home.size());
    }
    return {{u"path"_s, path}, {u"name"_s, QFileInfo(path).fileName()}, {u"folder"_s, folder}, {u"place"_s, place}};
}

} // namespace

Finder *Finder::create(QQmlEngine *, QJSEngine *)
{
    static auto *finder = new Finder(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(finder, QJSEngine::CppOwnership);
    return finder;
}

Finder::Finder(QObject *parent)
    : QObject(parent)
{
    m_worker.setMaxThreadCount(1);
}

Finder::~Finder()
{
    m_worker.clear();
    m_worker.waitForDone();
}

std::optional<double> Finder::solve(const QString &text)
{
    return Sum(text).solve();
}

QString Finder::calculate(const QString &text)
{
    if (const auto other = converted(text); !other.isEmpty()) {
        return other;
    }
    if (const auto other = counted(text); !other.isEmpty()) {
        return other;
    }
    const auto value = solve(text);
    // Without the noise of binary fractions.
    return value ? written(*value, 12) : QString();
}

QStringList Finder::index(const QString &root, int most)
{
    static const QSet<QString> boring{u"node_modules"_s, u"__pycache__"_s, u"target"_s, u"build"_s, u"venv"_s, u"dist"_s, u"snap"_s};
    QStringList paths;
    QStringList folders{root};
    // In breadth, so that what is close comes first if there is too much.
    for (qsizetype i = 0; i < folders.size() && paths.size() < most; ++i) {
        const auto entries =
            QDir(folders[i]).entryInfoList(QDir::Files | QDir::Dirs | QDir::NoDotAndDotDot | QDir::NoSymLinks, QDir::Name);
        for (const auto &entry : entries) {
            paths << (entry.isDir() ? entry.filePath() + u'/' : entry.filePath());
            if (entry.isDir() && !boring.contains(entry.fileName())) {
                folders << entry.filePath();
            }
        }
    }
    return paths;
}

QStringList Finder::match(const QStringList &paths, const QString &words, int most)
{
    const auto wanted = words.simplified().split(u' ', Qt::SkipEmptyParts);
    if (wanted.isEmpty()) {
        return {};
    }
    QList<std::pair<int, QString>> found;
    for (const auto &path : paths) {
        const bool folder = path.endsWith(u'/');
        const auto end = folder ? path.size() - 1 : path.size();
        const auto begin = path.lastIndexOf(u'/', end - 1) + 1;
        const auto name = QStringView(path).mid(begin, end - begin);
        int score = 0;
        for (const auto &word : wanted) {
            const auto at = name.indexOf(word, 0, Qt::CaseInsensitive);
            if (at < 0) {
                score = -1;
                break;
            }
            score += at == 0 ? 30 : !name[at - 1].isLetterOrNumber() ? 20 : 10;
        }
        if (score > 0) {
            // Short names and those close to home are more likely meant.
            score = score * 100 - int(qMin<qsizetype>(name.size(), 90)) - int(path.count(u'/')) * 5;
            found.emplace_back(score, path);
        }
    }
    std::ranges::stable_sort(found, [](const auto &a, const auto &b) { return a.first > b.first; });
    QStringList best;
    for (const auto &[score, path] : found) {
        if (best.size() == most) {
            break;
        }
        best << path;
    }
    return best;
}

QList<std::pair<qint64, QString>> Finder::readRecent(const QByteArray &list)
{
    QList<std::pair<qint64, QString>> found;
    QXmlStreamReader xml(list);
    QString path;
    qint64 time = 0;
    bool secret = false;
    while (!xml.atEnd()) {
        const auto token = xml.readNext();
        if (token == QXmlStreamReader::StartElement && xml.name() == "bookmark"_L1) {
            const QUrl url(xml.attributes().value("href"_L1).toString());
            path = url.isLocalFile() ? url.toLocalFile() : QString();
            time = 0;
            secret = false;
            for (const auto name : {"added"_L1, "modified"_L1, "visited"_L1}) {
                time = std::max(time, QDateTime::fromString(xml.attributes().value(name).toString(), Qt::ISODate).toSecsSinceEpoch());
            }
        } else if (token == QXmlStreamReader::StartElement && xml.name() == "private"_L1) {
            secret = true;
        } else if (token == QXmlStreamReader::EndElement && xml.name() == "bookmark"_L1 && !path.isEmpty() && !secret) {
            found << std::pair{time, path};
        }
    }
    return found;
}

void Finder::recall(const QStringList &own)
{
    // Not together with the search, which throws away what waits.
    QThreadPool::globalInstance()->start([self = QPointer(this), own] {
        QList<std::pair<qint64, QString>> used;
        const auto shared = QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + u"/recently-used.xbel"_s;
        constexpr qint64 most = 4'000'000;
        if (QFile file(shared); file.size() < most && file.open(QIODevice::ReadOnly)) {
            used = readRecent(file.readAll());
        }
        for (const auto &one : own) {
            used << std::pair{one.section(u' ', 0, 0).toLongLong(), one.section(u' ', 1)};
        }
        std::stable_sort(used.begin(), used.end(), [](const auto &a, const auto &b) { return a.first > b.first; });
        const QString home = QDir::homePath() + u'/';
        QVariantList files;
        QSet<QString> seen;
        for (const auto &[time, path] : std::as_const(used)) {
            // Nothing that is only there for a while.
            const bool passing = path.startsWith("/run/"_L1) || path.startsWith("/tmp/"_L1);
            if (files.size() == 20 || seen.contains(path) || (passing && !path.startsWith(home))) {
                continue;
            }
            seen.insert(path);
            // A NAS is only asked when somebody wants the file, it may be off.
            if (path.startsWith("/media/pideck/"_L1) || QFileInfo::exists(path)) {
                files << about(path, false);
            }
        }
        QMetaObject::invokeMethod(qApp, [self, files] {
            if (self && files != self->m_recent) {
                self->m_recent = files;
                Q_EMIT self->recentChanged();
            }
        });
    });
}

void Finder::look(const QString &words)
{
    const int question = ++m_question;
    if (Session::isSimulated() || words.trimmed().size() < 2) {
        if (!m_files.isEmpty()) {
            m_files.clear();
            Q_EMIT filesChanged();
        }
        return;
    }
    // Only the last question matters.
    m_worker.clear();
    m_worker.start([this, question, words] {
        constexpr int fresh = 120'000;
        if (!m_age.isValid() || m_age.elapsed() > fresh) {
            m_index = index(QDir::homePath(), 60'000);
            m_age.start();
        }
        QVariantList files;
        const auto best = match(m_index, words, 6);
        for (const auto &one : best) {
            const bool folder = one.endsWith(u'/');
            files << about(folder ? one.chopped(1) : one, folder);
        }
        QMetaObject::invokeMethod(this, [this, question, files] {
            if (question == m_question && files != m_files) {
                m_files = files;
                Q_EMIT filesChanged();
            }
        });
    });
}
