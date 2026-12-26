// Emojis and characters are found by what they are called.
#include "signs.h"

#include <QLocale>
#include <QTest>

using namespace Qt::StringLiterals;

class SignsTest : public QObject
{
    Q_OBJECT

    Signs *m_signs = Signs::create(nullptr, nullptr);
    static QStringList signs(const QVariantList &found)
    {
        QStringList all;
        for (const auto &one : found) {
            all << one.toMap().value(u"sign"_s).toString();
        }
        return all;
    }

private Q_SLOTS:
    void initTestCase() { QLocale::setDefault(QLocale(QLocale::German, QLocale::Germany)); }

    void everyGroupHasSome()
    {
        const auto groups = Signs::groups();
        QCOMPARE(groups.size(), 10);
        for (const auto &group : groups) {
            const auto id = group.toMap().value(u"id"_s).toString();
            const auto all = signs(m_signs->find({}, id, 0));
            QVERIFY2(all.size() > 60, qPrintable(id));
            QVERIFY(!all.contains(QString()));
        }
    }

    void findsByNameInBothLanguages()
    {
        const auto find = [this](const QString &words) { return signs(m_signs->find(words, u"smileys"_s, 0)); };
        QCOMPARE(find(u"einhorn"_s).value(0), u"🦄"_s);
        QCOMPARE(find(u"unicorn"_s).value(0), u"🦄"_s);
        QCOMPARE(find(u"euro"_s).value(0), u"€"_s);
        // The one of the cards is called nothing else.
        QCOMPARE(find(u"herz"_s).mid(0, 2), (QStringList{u"♥️"_s, u"❤️"_s}));
        QCOMPARE(find(u"heart"_s).value(0), u"❤️"_s);
        QCOMPARE(find(u"daumen"_s).value(0), u"👍"_s);
        QCOMPARE(find(u"feuer"_s).value(0), u"🔥"_s);
        QVERIFY(find(u"pfeil rechts"_s).contains(u"→"_s));
        // Without the keys for it.
        QVERIFY(find(u"glucklich"_s) == find(u"glücklich"_s) && !find(u"glücklich"_s).isEmpty());
        QCOMPARE(find(u"ae"_s).value(0), u"ä"_s);
        QVERIFY(find(u"nichtsheisstso"_s).isEmpty());
        // Every word has to fit.
        QVERIFY(find(u"rotes herz"_s).size() < find(u"herz"_s).size());
        QCOMPARE(m_signs->find(u"einhorn"_s, {}, 0).first().toMap().value(u"name"_s).toString(), u"Einhorn"_s);
    }

    void skinHasColours()
    {
        const auto hand = [this](int tone) { return signs(m_signs->find(u"daumen hoch"_s, {}, tone)).value(0); };
        QCOMPARE(hand(0), u"👍"_s);
        QCOMPARE(hand(1), u"👍🏻"_s);
        QCOMPARE(hand(5), u"👍🏿"_s);
        // What has no skin stays as it is.
        QCOMPARE(signs(m_signs->find(u"einhorn"_s, {}, 3)).value(0), u"🦄"_s);
    }

    void namesTheLastOnes()
    {
        const auto last = m_signs->named({u"€"_s, u"👍🏿"_s, u"nothing"_s, u"🦄"_s});
        QCOMPARE(signs(last), (QStringList{u"€"_s, u"👍🏿"_s, u"🦄"_s}));
        QCOMPARE(last.first().toMap().value(u"name"_s).toString(), u"Euro"_s);
    }
};

QTEST_GUILESS_MAIN(SignsTest)
#include "signs_test.moc"
