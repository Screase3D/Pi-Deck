#include "finder.h"

#include "session.h"

#include <QCoreApplication>
#include <QDir>
#include <QDirIterator>
#include <QFileInfo>
#include <QLocale>
#include <QQmlEngine>
#include <QSet>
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

    std::optional<double> solve()
    {
        const auto value = add();
        skip();
        return m_good && m_at == m_text.size() && m_signs > 0 && std::isfinite(value) ? std::optional(value) : std::nullopt;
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
    const auto value = solve(text);
    if (!value) {
        return {};
    }
    // Without the noise of binary fractions.
    auto locale = QLocale();
    locale.setNumberOptions(QLocale::OmitGroupSeparator);
    return locale.toString(*value, 'g', 12);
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
        const auto home = QDir::homePath();
        const auto best = match(m_index, words, 6);
        for (const auto &one : best) {
            const bool folder = one.endsWith(u'/');
            const auto path = folder ? one.chopped(1) : one;
            auto place = QFileInfo(path).path();
            if (place.startsWith(home)) {
                place = u'~' + place.sliced(home.size());
            }
            files << QVariantMap{{u"path"_s, path}, {u"name"_s, QFileInfo(path).fileName()}, {u"folder"_s, folder}, {u"place"_s, place}};
        }
        QMetaObject::invokeMethod(this, [this, question, files] {
            if (question == m_question && files != m_files) {
                m_files = files;
                Q_EMIT filesChanged();
            }
        });
    });
}
