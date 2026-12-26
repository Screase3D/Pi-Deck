// The interface in its own session, with a stand-in for the helper and a
// touchscreen. See tests/interface.sh.
#include "daemon.h"
#include "desk.h"
#include "prefs.h"
#include "session.h"
#include "shell.h"

#include <QFile>
#include <QPointingDevice>
#include <QQmlApplicationEngine>
#include <QQuickItem>
#include <QQuickWindow>
#include <QRegularExpression>
#include <QTemporaryDir>
#include <QTest>

using namespace Qt::StringLiterals;

class DeskTest : public QObject
{
    Q_OBJECT

    QQmlApplicationEngine m_engine;
    QQuickWindow *m_window = nullptr;
    QPointingDevice *m_screen = QTest::createTouchDevice();

    QObject *item(const char *name) const { return m_window->findChild<QObject *>(QString::fromLatin1(name)); }
    static QQuickItem *below(QQuickItem *item, const QString &text, const char *property = "text")
    {
        if (item->isVisible() && item->property(property).toString() == text) {
            return item;
        }
        const auto children = item->childItems();
        for (auto *child : children) {
            if (auto *found = below(child, text, property)) {
                return found;
            }
        }
        return nullptr;
    }
    /// With a finger, which reaches items in another order than the mouse.
    void touch(const QPoint &at)
    {
        QTest::touchEvent(m_window, m_screen).press(0, at, m_window);
        QTest::qWait(60);
        QTest::touchEvent(m_window, m_screen).release(0, at, m_window);
        QTest::qWait(60);
    }
    static QByteArray orders()
    {
        QFile log(qEnvironmentVariable("PIDECK_ORDERS"));
        return log.open(QIODevice::ReadOnly) ? log.readAll() : QByteArray();
    }
    void touch(const QString &text)
    {
        auto *target = below(qobject_cast<QQuickItem *>(item("quickMenu")), text);
        QVERIFY2(target, qPrintable(text));
        touch(target->mapToScene({target->width() / 2, target->height() / 2}).toPoint());
    }
    static int active()
    {
        const auto windows = Desk::create(nullptr, nullptr)->windows();
        for (const auto &window : windows) {
            if (window.toMap().value(u"active"_s).toBool()) {
                return window.toMap().value(u"id"_s).toInt();
            }
        }
        return 0;
    }
    /// What the helper does when the handle is touched.
    void touchHandle()
    {
        auto *desk = Desk::create(nullptr, nullptr);
        desk->Home();
        QTRY_COMPARE(active(), 0);
        Q_EMIT desk->handleTouched();
        QTRY_VERIFY(item("quickMenu")->property("shown").toBool());
        QTest::qWait(400);
    }

private Q_SLOTS:
    void initTestCase()
    {
        Session::setSimulated();
        Daemon::useSessionBus();
        Prefs::create(nullptr, nullptr)->setProperty("setupDone", true);
        m_window = shell::open(m_engine);
        QVERIFY(m_window);
        m_window->show();
        m_window->requestActivate();
        QVERIFY(QTest::qWaitForWindowActive(m_window));
        QTRY_COMPARE(active(), 2);
    }

    void theHandleLeadsToTheStartPage()
    {
        touchHandle();
        touch(u"To the start page"_s);
        QTest::qWait(500);
        QCOMPARE(active(), 0);
        QVERIFY(!item("quickMenu")->property("shown").toBool());
        QCOMPARE(m_window->property("route").toString(), u"start"_s);
    }

    void closingTheMenuLeadsBack()
    {
        Desk::create(nullptr, nullptr)->activate(2);
        QTRY_COMPARE(active(), 2);
        touchHandle();
        touch(QPoint(300, 480));
        QTRY_COMPARE(active(), 2);
        QVERIFY(!item("quickMenu")->property("shown").toBool());
    }

    void anotherProgramCanBeChosen()
    {
        touchHandle();
        touch(u"Alpha"_s);
        QTRY_COMPARE(active(), 1);
        QTest::qWait(500);
        QCOMPARE(active(), 1);
    }

    void twoProgramsShareTheScreen()
    {
        auto *desk = Desk::create(nullptr, nullptr);
        QVERIFY(desk->pictures().contains(u"2"_s));
        touchHandle();
        auto *menu = qobject_cast<QQuickItem *>(item("quickMenu"));
        const auto button = [&](const QString &name) -> QPoint {
            const auto *one = below(menu, name, "icon");
            return one ? one->mapToScene({one->width() / 2, one->height() / 2}).toPoint() : QPoint();
        };
        // Alpha was in front, so Beta comes next to it.
        QCOMPARE(desk->windows().first().toMap().value(u"id"_s).toInt(), 1);
        touch(button(u"split"_s));
        QTRY_COMPARE(desk->pair().size(), 2);
        QTRY_VERIFY(orders().contains("\"split\""));
        QTRY_VERIFY(active() != 0);
        touchHandle();
        touch(u"60 : 40"_s);
        QTRY_VERIFY(orders().contains("\"share\": 60"));
        QCOMPARE(desk->share(), 60);
        QCOMPARE(desk->pair().size(), 2);
        QTRY_VERIFY(active() != 0);
        touchHandle();
        touch(button(u"fill"_s));
        QTRY_VERIFY(orders().contains("\"fill\""));
        QVERIFY(desk->pair().isEmpty());
        desk->activate(1);
        QTRY_COMPARE(active(), 1);
    }

    void windowsMoveBetweenSpaces()
    {
        auto *desk = Desk::create(nullptr, nullptr);
        auto *box = qobject_cast<QQuickItem *>(item("spacesBox"));
        const auto middle = [](QQuickItem *one) { return one->mapToScene({one->width() / 2, one->height() / 2}).toPoint(); };
        const auto spaceOf = [desk](int id) {
            const auto windows = desk->windows();
            for (const auto &window : windows) {
                if (window.toMap().value(u"id"_s).toInt() == id) {
                    return window.toMap().value(u"space"_s).toInt();
                }
            }
            return 0;
        };
        QCOMPARE(desk->spaces(), 1);
        desk->Key(u"spaces"_s);
        QTRY_VERIFY(box->property("shown").toBool());
        QTRY_COMPARE(active(), 0);
        QTest::qWait(400);
        // One of its own, and the next one that is still free.
        QCOMPARE(box->property("cards").toInt(), 2);
        auto *beta = below(box, u"Beta"_s);
        auto *free = below(box, u"New workspace"_s);
        QVERIFY(beta && free);
        const auto from = middle(beta) - QPoint(0, 40), to = middle(free) - QPoint(0, 90);
        QTest::touchEvent(m_window, m_screen).press(0, from, m_window);
        for (int i = 1; i <= 8; ++i) {
            QTest::qWait(16);
            QTest::touchEvent(m_window, m_screen).move(0, from + (to - from) * i / 8, m_window);
        }
        QTest::touchEvent(m_window, m_screen).release(0, to, m_window);
        QTRY_VERIFY(orders().contains(R"({"move": {"space": 2, "window": 2}})"));
        QTRY_COMPARE(spaceOf(2), 2);
        QCOMPARE(desk->spaces(), 2);
        QVERIFY(box->property("shown").toBool());
        QTRY_COMPARE(box->property("cards").toInt(), 3);
        // A digit does the same, and the focus goes along.
        QTest::qWait(200);
        auto *alpha = below(box, u"Alpha"_s)->parentItem()->parentItem();
        alpha->forceActiveFocus();
        QTest::keyClick(m_window, Qt::Key_2);
        QTRY_COMPARE(spaceOf(1), 2);
        QTest::qWait(200);
        QCOMPARE(m_window->activeFocusItem()->property("name").toString(), u"Alpha"_s);
        QTest::keyClick(m_window, Qt::Key_1);
        QTRY_COMPARE(spaceOf(1), 1);

        // Esc leads back, a touch to the window.
        QTest::keyClick(m_window, Qt::Key_Escape);
        QTRY_COMPARE(active(), 1);
        QVERIFY(!box->property("shown").toBool());
        QCOMPARE(desk->space(), 1);
        desk->Key(u"spaces"_s);
        QTRY_VERIFY(box->property("shown").toBool());
        QTest::qWait(400);
        touch(middle(below(box, u"Beta"_s)) - QPoint(0, 40));
        QTRY_COMPARE(active(), 2);
        QTRY_COMPARE(desk->space(), 2);
        QVERIFY(!box->property("shown").toBool());

        // Without a window of its own it is the start page that is seen.
        desk->Key(u"spaces"_s);
        QTRY_VERIFY(box->property("shown").toBool());
        QTest::qWait(400);
        touch(middle(below(box, u"New workspace"_s)));
        QTRY_VERIFY(orders().contains("{\"go\": 3}"));
        QTRY_VERIFY(!box->property("shown").toBool());
        QCOMPARE(m_window->property("route").toString(), u"start"_s);
        desk->Key(u"space-before"_s);
        QTRY_VERIFY(orders().contains("{\"step\": -1}"));
        desk->Key(u"space-take-next"_s);
        QTRY_VERIFY(orders().contains("{\"take\": 1}"));
        desk->moveTo(2, 1);
        desk->activate(1);
        QTRY_COMPARE(active(), 1);
        QTRY_COMPARE(desk->spaces(), 1);
    }

    void aProgramGetsSmall()
    {
        auto *desk = Desk::create(nullptr, nullptr);
        QCOMPARE(active(), 1);
        desk->makeSmall(1);
        QTRY_VERIFY(orders().contains("{\"small\": 1}"));
        QTRY_VERIFY(desk->windows().first().toMap().value(u"small"_s).toBool());
        // Whatever needs all of the screen gets it.
        QVERIFY(!orders().contains("{\"clear\": true}"));
        touchHandle();
        QTRY_VERIFY(orders().contains("{\"clear\": true}"));
        auto *large = below(qobject_cast<QQuickItem *>(item("quickMenu")), u"fill"_s, "icon");
        QVERIFY(large);
        touch(large->mapToScene({large->width() / 2, large->height() / 2}).toPoint());
        QTRY_VERIFY(orders().contains("{\"clear\": false}"));
        QTRY_VERIFY(orders().contains("{\"fill\": 1}"));
        QTRY_COMPARE(active(), 1);
        QVERIFY(!desk->windows().first().toMap().value(u"small"_s).toBool());
    }

    void theBarShowsTheTime()
    {
        auto *desk = Desk::create(nullptr, nullptr);
        auto *prefs = Prefs::create(nullptr, nullptr);
        QVERIFY(desk->bar().isEmpty());
        prefs->setProperty("bar", true);
        QTRY_VERIFY(!desk->bar().isEmpty());
        const auto last = [desk] { return desk->bar().value(u"items"_s).toList().last().toMap(); };
        QCOMPARE(last().value(u"id"_s).toString(), u"clock"_s);
        const QRegularExpression time(u"^\\d\\d:\\d\\d$"_s);
        QTRY_VERIFY(time.match(last().value(u"text"_s).toString()).hasMatch());
        QTRY_VERIFY(orders().contains("{\"bar\": {"));
        // The time leads to the day.
        Q_EMIT desk->barTouched(u"clock"_s);
        QTRY_VERIFY(item("today")->property("shown").toBool());
        QTest::keyClick(m_window, Qt::Key_Escape);
        QTRY_COMPARE(active(), 1);
        prefs->setProperty("bar", false);
        QTRY_VERIFY(orders().contains("{\"bar\": null}"));
    }

    void whatWasCopiedGoesIntoTheProgram()
    {
        auto *desk = Desk::create(nullptr, nullptr);
        QCOMPARE(desk->clips(), QStringList({u"the second text"_s, u"the first text"_s}));
        desk->Key(u"clipboard"_s);
        QTRY_VERIFY(item("clipBox")->property("shown").toBool());
        QTRY_COMPARE(active(), 0);
        QTest::qWait(400);
        auto *text = below(qobject_cast<QQuickItem *>(item("clipBox")), u"the first text"_s);
        QVERIFY(text);
        touch(text->mapToScene({text->width() / 2, text->height() / 2}).toPoint());
        QTRY_VERIFY(orders().contains(R"({"paste": {"terminal": false, "text": "the first text", "typed": false, "window": 1}})"));
        QTRY_COMPARE(active(), 1);
        QVERIFY(!item("clipBox")->property("shown").toBool());

        // Leaving it changes nothing.
        desk->Key(u"clipboard"_s);
        QTRY_VERIFY(item("clipBox")->property("shown").toBool());
        QTest::keyClick(m_window, Qt::Key_Escape);
        QTRY_COMPARE(active(), 1);

        // What is kept comes first and survives everything.
        auto *box = item("clipBox");
        const auto texts = [box] { return box->property("texts").toStringList(); };
        desk->Key(u"clipboard"_s);
        QTRY_VERIFY(box->property("shown").toBool());
        QTRY_COMPARE(active(), 0);
        QTest::qWait(300);
        QTest::keyClick(m_window, Qt::Key_Down);
        QTest::keyClick(m_window, Qt::Key_F);
        QTRY_COMPARE(texts(), (QStringList{u"the first text"_s, u"the second text"_s}));
        desk->clearClips();
        QTRY_COMPARE(texts(), QStringList{u"the first text"_s});
        QTest::qWait(100);
        QTest::keyClick(m_window, Qt::Key_Delete);
        QTRY_VERIFY(texts().isEmpty());
        QVERIFY(Prefs::create(nullptr, nullptr)->property("pinnedClips").toStringList().isEmpty());
        QTest::keyClick(m_window, Qt::Key_Escape);
        QTRY_COMPARE(active(), 1);

        Prefs::create(nullptr, nullptr)->setProperty("clipHistory", false);
        QTRY_VERIFY(desk->clips().isEmpty());
        Prefs::create(nullptr, nullptr)->setProperty("clipHistory", true);
    }

    void theListOfKeysLeadsBack()
    {
        auto *desk = Desk::create(nullptr, nullptr);
        desk->Key(u"help"_s);
        QTRY_VERIFY(item("keysBox")->property("shown").toBool());
        QTRY_COMPARE(active(), 0);
        QTest::keyClick(m_window, Qt::Key_Escape);
        QTRY_COMPARE(active(), 1);
    }

    void coloursGoToTheHelper()
    {
        auto *desk = Desk::create(nullptr, nullptr);
        auto *prefs = Prefs::create(nullptr, nullptr);
        QCOMPARE(desk->colours().value(u"saturation"_s).toReal(), 1.0);
        prefs->setProperty("tintSaturation", 130);
        prefs->setProperty("tintBlack", 5);
        QTRY_VERIFY(orders().contains(R"("saturation": 1.3)"));
        QTRY_COMPARE(desk->colours().value(u"black"_s).toReal(), 0.05);
        prefs->setProperty("tintSaturation", 100);
        prefs->setProperty("tintBlack", 0);
        desk->setRange(u"full"_s);
        QTRY_VERIFY(orders().contains(R"({"range": "full"})"));
        QTRY_COMPARE(desk->range().value(u"now"_s).toString(), u"full"_s);
    }

    void thePowerButtonAsks()
    {
        auto *desk = Desk::create(nullptr, nullptr);
        QCOMPARE(active(), 1);
        desk->Power();
        QTRY_COMPARE(active(), 0);
        QTRY_VERIFY(item("powerMenu")->property("shown").toBool());
        QTest::keyClick(m_window, Qt::Key_Escape);
        // Back to where the user was.
        QTRY_COMPARE(active(), 1);
        QVERIFY(!item("powerMenu")->property("shown").toBool());

        desk->Power();
        QTRY_VERIFY(item("powerMenu")->property("shown").toBool());
        QTest::qWait(300);
        auto *off = below(qobject_cast<QQuickItem *>(item("powerMenu")), u"Screen off"_s);
        QVERIFY(off);
        touch(off->mapToScene({off->width() / 2, off->height() / 2}).toPoint());
        QTRY_VERIFY(orders().contains("{\"screen\": false}"));
        QTRY_COMPARE(active(), 1);
    }

    void theHandleFollowsTheSettings()
    {
        auto *prefs = Prefs::create(nullptr, nullptr);
        prefs->setProperty("edgeWidth", 48);
        prefs->setProperty("edgeWay", u"swipe"_s);
        QTRY_VERIFY(orders().contains("\"width\": 48"));
        QTRY_VERIFY(orders().contains("\"way\": \"swipe\""));
    }
};

int main(int argc, char *argv[])
{
    qputenv("PIDECK_SESSION", "1");
    QTemporaryDir dir;
    qputenv("PIDECK_ORDERS", dir.filePath(u"orders"_s).toUtf8());
    QGuiApplication app(argc, argv);
    DeskTest test;
    return QTest::qExec(&test, argc, argv);
}
#include "desk_test.moc"
