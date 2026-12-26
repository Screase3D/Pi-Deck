#include "signs.h"

#include <QFile>
#include <QHash>
#include <QLocale>
#include <QQmlEngine>
#include <QSet>

#include <algorithm>

using namespace Qt::StringLiterals;

namespace {

/// Without capitals and without the dots on top, because not every keyboard
/// has them.
QString folded(const QString &text)
{
    const QString parts = text.normalized(QString::NormalizationForm_KD).toCaseFolded();
    QString plain;
    plain.reserve(parts.size());
    for (const QChar c : parts) {
        if (!c.isMark()) {
            plain += c;
        }
    }
    return plain;
}

/// How well a word fits, 0 if it does not.
int rate(const QStringList &words, qsizetype second, const QString &wanted)
{
    int best = 0;
    for (qsizetype i = 0; i < words.size() && best < 100; ++i) {
        const auto &word = words[i];
        const bool name = i == 0 || i == second;
        const int first = name ? 20 : 0;
        if (word == wanted) {
            best = std::max(best, 80 + first);
        } else if (const auto parts = word.split(u' '); name && parts.contains(wanted)) {
            // "Red heart" is more of a heart than a face with some.
            best = std::max(best, 95 - 2 * int(std::min(parts.size(), qsizetype(6))));
        } else if (word.startsWith(wanted)) {
            best = std::max(best, 50 + first);
        } else if (word.contains(u' ' + wanted)) {
            best = std::max(best, 30 + first);
        }
    }
    return best;
}

/// Those most people mean, among others that fit as well.
bool isCommon(const QString &sign)
{
    static const QSet<QString> common{u"😂"_s, u"❤️"_s, u"🤣"_s, u"👍"_s, u"😭"_s, u"🙏"_s, u"😘"_s, u"😍"_s, u"😊"_s, u"🎉"_s, u"😁"_s, u"😅"_s,
                                      u"🔥"_s, u"😎"_s, u"😉"_s, u"👋"_s, u"💪"_s, u"✅"_s, u"👏"_s, u"🤔"_s, u"😀"_s, u"→"_s};
    return common.contains(sign);
}

QVariantMap entry(const QString &sign, const QString &name, const QString &group)
{
    return {{u"sign"_s, sign}, {u"name"_s, name}, {u"text"_s, group == "text"_L1}};
}

} // namespace

Signs *Signs::create(QQmlEngine *, QJSEngine *)
{
    static Signs signs{nullptr};
    QJSEngine::setObjectOwnership(&signs, QJSEngine::CppOwnership);
    return &signs;
}

QVariantList Signs::groups()
{
    const auto group = [](const QString &id, const QString &sign) { return QVariantMap{{u"id"_s, id}, {u"sign"_s, sign}}; };
    return {
        group(u"smileys"_s, u"😀"_s), group(u"people"_s, u"👋"_s),     group(u"nature"_s, u"🐻"_s),
        group(u"food"_s, u"🍕"_s),    group(u"travel"_s, u"🚀"_s),     group(u"activities"_s, u"⚽"_s),
        group(u"objects"_s, u"💡"_s), group(u"symbols"_s, u"❤️"_s),    group(u"flags"_s, u"🏁"_s),
        group(u"text"_s, u"Ω"_s),
    };
}

void Signs::load()
{
    if (!m_signs.isEmpty()) {
        return;
    }
    QFile file(u":/signs/signs.txt"_s);
    if (!file.open(QIODevice::ReadOnly)) {
        return;
    }
    const bool german = QLocale().language() == QLocale::German;
    const auto lines = QString::fromUtf8(file.readAll()).split(u'\n', Qt::SkipEmptyParts);
    m_signs.reserve(lines.size());
    for (const auto &line : lines) {
        const auto parts = line.split(u'\t');
        if (parts.size() != 5) {
            continue;
        }
        const auto &own = german ? parts[3] : parts[4];
        const auto &other = german ? parts[4] : parts[3];
        m_signs << Sign{parts[0], parts[1], parts[2].split(u' ', Qt::SkipEmptyParts), own.section(u';', 0, 0),
                        folded(own + u';' + other).split(u';'), own.count(u';') + 1};
    }
}

QVariantList Signs::find(const QString &words, const QString &group, int tone)
{
    load();
    const auto shown = [tone](const Sign &sign) {
        return entry(tone > 0 && tone <= sign.tones.size() ? sign.tones[tone - 1] : sign.sign, sign.name, sign.group);
    };
    QVariantList found;
    const auto wanted = folded(words).split(u' ', Qt::SkipEmptyParts);
    if (wanted.isEmpty()) {
        for (const auto &sign : std::as_const(m_signs)) {
            if (sign.group == group) {
                found << shown(sign);
            }
        }
        return found;
    }
    QList<std::pair<int, const Sign *>> rated;
    for (const auto &sign : std::as_const(m_signs)) {
        int sum = 0;
        for (const auto &word : wanted) {
            const int value = sign.sign == words.trimmed() ? 100 : rate(sign.words, sign.second, word);
            if (value == 0) {
                sum = 0;
                break;
            }
            sum += value;
        }
        if (sum > 0) {
            rated << std::pair{sum + (isCommon(sign.sign) ? 6 : 0), &sign};
        }
    }
    std::stable_sort(rated.begin(), rated.end(), [](const auto &a, const auto &b) { return a.first > b.first; });
    // Nobody looks further than that.
    constexpr qsizetype most = 120;
    for (qsizetype i = 0; i < std::min(most, rated.size()); ++i) {
        found << shown(*rated[i].second);
    }
    return found;
}

QVariantList Signs::named(const QStringList &signs)
{
    load();
    QHash<QString, const Sign *> known;
    for (const auto &sign : std::as_const(m_signs)) {
        for (const auto &one : QStringList{sign.sign} + sign.tones) {
            if (signs.contains(one)) {
                known.insert(one, &sign);
            }
        }
    }
    QVariantList found;
    for (const auto &sign : signs) {
        if (const auto *one = known.value(sign)) {
            found << entry(sign, one->name, one->group);
        }
    }
    return found;
}
