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
        QTRY_VERIFY(orders().contains(R"({"paste": {"terminal": false, "text": "the first text", "window": 1}})"));
        QTRY_COMPARE(active(), 1);
        QVERIFY(!item("clipBox")->property("shown").toBool());

        // Leaving it changes nothing.
        desk->Key(u"clipboard"_s);
        QTRY_VERIFY(item("clipBox")->property("shown").toBool());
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
