// Operates the real interface with keys and the mouse. The daemon has to run
// as a simulation on the session bus, see tests/interface.sh.
#include "chat.h"
#include "daemon.h"
#include "exam.h"
#include "idle.h"
#include "network.h"
#include "prefs.h"
#include "remote.h"
#include "session.h"
#include "shell.h"
#include "store.h"
#include "timers.h"

#include <QImage>
#include <QJSValue>
#include <QPainter>
#include <QQmlApplicationEngine>
#include <QQmlComponent>
#include <QQuickItem>
#include <QQuickWindow>
#include <QRegularExpression>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QTest>
#include <QTranslator>

using namespace Qt::StringLiterals;

class ShellTest : public QObject
{
    Q_OBJECT

    QQmlApplicationEngine m_engine;
    QQuickWindow *m_window = nullptr;

    QString route() const { return m_window->property("route").toString(); }
    QObject *item(const char *name) const { return m_window->findChild<QObject *>(QString::fromLatin1(name)); }
    QQuickItem *page() const { return item("host")->property("page").value<QQuickItem *>(); }
    QQuickItem *focus() const { return m_window->activeFocusItem(); }
    /// Finds by name what a loader has built.
    static QQuickItem *below(QQuickItem *item, const char *name)
    {
        if (item->objectName() == QLatin1StringView(name)) {
            return item;
        }
        const auto children = item->childItems();
        for (auto *child : children) {
            if (auto *found = below(child, name)) {
                return found;
            }
        }
        return nullptr;
    }
    /// What of the item can be seen, nothing if it has been scrolled away.
    static QRectF seenPart(const QQuickItem *item)
    {
        QRectF rect = item->mapRectToScene(QRectF(0, 0, item->width(), item->height()));
        for (auto *above = item->parentItem(); above; above = above->parentItem()) {
            if (above->clip()) {
                rect &= above->mapRectToScene(QRectF(0, 0, above->width(), above->height()));
            }
        }
        return rect;
    }
    static void collect(QQuickItem *item, QList<QQuickItem *> &found)
    {
        if (!item->isVisible() || item->opacity() == 0) {
            return;
        }
        if (item->activeFocusOnTab() && item->width() > 0) {
            found << item;
        }
        const auto children = item->childItems();
        for (auto *child : children) {
            collect(child, found);
        }
    }
    /// Two things to touch that lie on top of each other, or nothing.
    QString covered() const
    {
        QList<QQuickItem *> all;
        collect(page(), all);
        if (auto *tabs = qobject_cast<QQuickItem *>(item("pivot")); tabs && tabs->isEnabled()) {
            collect(tabs, all);
        }
        for (qsizetype i = 0; i < all.size(); ++i) {
            for (qsizetype j = i + 1; j < all.size(); ++j) {
                const auto both = seenPart(all[i]) & seenPart(all[j]);
                if (both.width() > 3 && both.height() > 3 && !all[i]->isAncestorOf(all[j])) {
                    const auto name = [](QQuickItem *item) {
                        const auto text = item->property("text").toString() + item->property("label").toString();
                        return QString::fromLatin1(item->metaObject()->className()) + u" \""_s + text + u'"';
                    };
                    return u"%1: %2 and %3"_s.arg(route(), name(all[i]), name(all[j]));
                }
            }
        }
        return {};
    }
    void truncated(QQuickItem *item, QStringList &found) const
    {
        if (!item->isVisible() || item->opacity() == 0) {
            return;
        }
        if (item->property("truncated").toBool()) {
            found << item->property("text").toString();
        }
        const auto children = item->childItems();
        for (auto *child : children) {
            truncated(child, found);
        }
    }
    /// The focus is on something of the open page.
    bool focusOnPage() const { return focus() && focus()->activeFocusOnTab() && page()->isAncestorOf(focus()); }
    bool focusIn(QObject *box) const { return focus() && qobject_cast<QQuickItem *>(box)->isAncestorOf(focus()); }
    void key(Qt::Key key, int times = 1)
    {
        for (int i = 0; i < times; ++i) {
            QTest::keyClick(m_window, key);
            QTest::qWait(30);
        }
    }
    void type(const char *text)
    {
        for (const char *c = text; *c; ++c) {
            QTest::keyClick(m_window, *c);
        }
    }
    void open(const char *name)
    {
        QMetaObject::invokeMethod(m_window, "open", Q_ARG(QString, QString::fromLatin1(name)));
        QTRY_COMPARE(route(), QString::fromLatin1(name));
        QTest::qWait(400);
    }
    static QVariantMap config() { return Daemon::instance()->settings().value(u"config"_s).toMap(); }

private Q_SLOTS:
    void initTestCase()
    {
        Session::setSimulated();
        Daemon::useSessionBus();
        m_window = shell::open(m_engine);
        QVERIFY(m_window);
        m_window->show();
        m_window->requestActivate();
        QVERIFY(QTest::qWaitForWindowActive(m_window));
        QTRY_VERIFY(Daemon::instance()->connected());
        QTRY_VERIFY(!config().isEmpty());
    }

    /// A page with a mistake is not good enough, even if it works.
    void init() { QTest::failOnWarning(QRegularExpression(u"qrc:/qt/qml/PiDeck"_s)); }

    void setupEndsWithEnter()
    {
        QVERIFY(item("setup")->property("active").toBool());
        // The arrow keys must not reach the page behind it.
        key(Qt::Key_Up, 3);
        key(Qt::Key_Down, 3);
        QCOMPARE(route(), u"start"_s);
        auto *setup = item("setup")->property("item").value<QObject *>();
        const auto steps = setup->property("steps").toList().size();
        QVERIFY(steps > 4);
        for (int i = 0; i < steps; ++i) {
            QMetaObject::invokeMethod(setup, "go", Q_ARG(int, i + 1));
        }
        QTRY_VERIFY(!item("setup")->property("active").toBool());
        QTRY_VERIFY(focusOnPage());
    }

    void tabGoesThroughEveryPage()
    {
        open("start");
        const auto pages = m_window->property("pages").toMap().keys();
        QStringList seen;
        for (qsizetype i = 0; i < pages.size(); ++i) {
            seen << route();
            // The monitor only shows, there is nothing to choose.
            if (route() != "monitor"_L1 && route() != "history"_L1) {
                QTRY_VERIFY2(focusOnPage(), qPrintable(route()));
            }
            if (route() == "files"_L1) {
                // Leads to the other side there.
                auto *before = focus();
                key(Qt::Key_Tab);
                QTRY_VERIFY(focus() != before && focusOnPage());
                QCOMPARE(route(), u"files"_s);
                QMetaObject::invokeMethod(m_window, "step", Q_ARG(int, 1));
            } else {
                key(Qt::Key_Tab);
            }
            QTest::qWait(350);
        }
        QCOMPARE(route(), u"start"_s);
        seen.sort();
        QCOMPARE(seen, pages);
        key(Qt::Key_Backtab);
        QVERIFY(route() != "start"_L1);
        key(Qt::Key_Escape);
        // The last page belongs to the settings and leads there first.
        QCOMPARE(route(), u"settings"_s);
        key(Qt::Key_Escape);
        QCOMPARE(route(), u"start"_s);
    }

    void filesGoFromOneSideToTheOther()
    {
        QTemporaryDir dir;
        const auto write = [&dir](const QString &name) {
            QFile file(dir.filePath(name));
            QVERIFY(file.open(QIODevice::WriteOnly));
            file.write("text");
        };
        QDir(dir.path()).mkpath(u"a/inner"_s);
        QDir(dir.path()).mkpath(u"b"_s);
        QDir(dir.path()).mkpath(u"c"_s);
        write(u"a/one.txt"_s);
        write(u"a/two.txt"_s);
        open("files");
        auto *left = below(page(), "leftPane");
        auto *right = below(page(), "rightPane");
        QVERIFY(left && right);
        QMetaObject::invokeMethod(right, "enter", Q_ARG(QString, dir.filePath(u"b"_s)), Q_ARG(QVariant, QString()));
        QMetaObject::invokeMethod(left, "enter", Q_ARG(QString, dir.filePath(u"a"_s)), Q_ARG(QVariant, u"one.txt"_s));
        const auto count = [](QQuickItem *pane) { return pane->property("folder").value<QObject *>()->property("count").toInt(); };
        QTRY_COMPARE(count(left), 3);
        QTRY_COMPARE(left->property("entry").value<QQuickItem *>()->property("name").toString(), u"one.txt"_s);
        left->property("entry").value<QQuickItem *>()->forceActiveFocus();
        key(Qt::Key_Down);
        key(Qt::Key_Up);
        QTRY_COMPARE(focus()->property("name").toString(), u"one.txt"_s);
        // The row with the focus, or what was chosen.
        key(Qt::Key_F5);
        QTRY_COMPARE(count(right), 1);
        key(Qt::Key_Space);
        key(Qt::Key_Down);
        key(Qt::Key_Space);
        key(Qt::Key_F6);
        auto *menu = item("menuBox");
        QTRY_VERIFY(menu->property("shown").toBool());
        // Keeps both of them.
        key(Qt::Key_Return);
        QTRY_COMPARE(count(left), 1);
        QTRY_COMPARE(count(right), 3);
        QVERIFY(QFile::exists(dir.filePath(u"b/one (2).txt"_s)));

        key(Qt::Key_Tab);
        // The rows of a folder that has just been read again take a moment.
        QTRY_VERIFY(right->isAncestorOf(focus()) && focus()->property("name").isValid());
        key(Qt::Key_F2);
        QTRY_VERIFY(item("input")->property("shown").toBool());
        type("new.txt");
        key(Qt::Key_Return);
        QTRY_VERIFY(QFile::exists(dir.filePath(u"b/new.txt"_s)));
        // Still on this side, although the row has gone.
        QTRY_VERIFY(right->isAncestorOf(focus()) && focus()->property("name").isValid());
        // As tiles, with pictures of the pictures. The arrows go in both
        // directions then.
        QImage photo(300, 200, QImage::Format_RGB32);
        photo.fill(Qt::red);
        for (int i = 0; i < 6; ++i) {
            QVERIFY(photo.save(dir.filePath(u"c/photo %1.png"_s.arg(i))));
        }
        Prefs::create(nullptr, nullptr)->setProperty("fileTiles", true);
        QMetaObject::invokeMethod(right, "enter", Q_ARG(QString, dir.filePath(u"c"_s)), Q_ARG(QVariant, QString()));
        QTRY_COMPARE(count(right), 6);
        // Whoever comes in is in the first one.
        QTRY_COMPARE(focus()->property("name").toString(), u"photo 0.png"_s);
        QTRY_VERIFY(focus()->property("pictured").toBool());
        key(Qt::Key_Right);
        QTRY_COMPARE(focus()->property("name").toString(), u"photo 1.png"_s);
        key(Qt::Key_Down);
        QTRY_COMPARE(focus()->property("name").toString(), u"photo 5.png"_s);
        Prefs::create(nullptr, nullptr)->setProperty("fileTiles", false);
        QMetaObject::invokeMethod(right, "enter", Q_ARG(QString, dir.filePath(u"b"_s)), Q_ARG(QVariant, QString()));
        QTRY_COMPARE(count(right), 3);
        QTRY_COMPARE(focus()->property("name").toString(), u"new.txt"_s);
        QCOMPARE(focus()->property("index").toInt(), 0);
        // Up again, and the focus is where it came from.
        key(Qt::Key_Backspace);
        QTRY_COMPARE(right->property("path").toString(), dir.path());
        QTRY_COMPARE(focus()->property("name").toString(), u"b"_s);
        QMetaObject::invokeMethod(left, "enter", Q_ARG(QString, QDir::homePath()), Q_ARG(QVariant, QString()));
        QMetaObject::invokeMethod(right, "enter", Q_ARG(QString, QDir::homePath()), Q_ARG(QVariant, QString()));
    }

    void theClockSpeaks()
    {
        QQmlComponent component(qmlEngine(m_window));
        component.setData("import QtQuick\nimport PiDeck\nQtObject { function say(h: int, m: int): string { return Fmt.spokenTime(new Date(2026, 0, 1, h, m)).join(\" \"); } }", {});
        const std::unique_ptr<QObject> speaker(component.create());
        QVERIFY2(speaker, qPrintable(component.errorString()));
        const auto say = [&](int hours, int minutes) {
            QString text;
            QMetaObject::invokeMethod(speaker.get(), "say", Q_RETURN_ARG(QString, text), Q_ARG(int, hours), Q_ARG(int, minutes));
            return text;
        };
        const bool german = QLocale().name().startsWith("de"_L1);
        QCOMPARE(say(9, 22), german ? u"Es ist zwanzig nach neun"_s : u"It is twenty past nine"_s);
        QCOMPARE(say(12, 58), german ? u"Es ist ein Uhr"_s : u"It is one o’clock"_s);
        QCOMPARE(say(23, 45), german ? u"Es ist Viertel vor zwölf"_s : u"It is a quarter to twelve"_s);
        QCOMPARE(say(8, 25), german ? u"Es ist fünf vor halb neun"_s : u"It is twenty-five past eight"_s);
        QCOMPARE(say(0, 32), german ? u"Es ist halb eins"_s : u"It is half past twelve"_s);
        QCOMPARE(say(8, 35), german ? u"Es ist fünf nach halb neun"_s : u"It is twenty-five to nine"_s);
    }

    void aSharedFolderIsConnected()
    {
        open("files");
        QMetaObject::invokeMethod(page(), "askForShare", Q_ARG(QVariant, QVariantMap()), Q_ARG(QString, QString()));
        auto *form = item("form");
        QTRY_VERIFY(form->property("shown").toBool());
        type("missing");
        key(Qt::Key_Return);
        type("Games");
        key(Qt::Key_Return, 3);
        // Comes back with what was typed in and says what is wrong.
        QTRY_VERIFY(!form->property("problem").toString().isEmpty());
        QVERIFY(form->property("shown").toBool());
        type("nas");
        key(Qt::Key_Return, 4);
        QTRY_VERIFY(page()->property("here").value<QQuickItem *>()->property("path").toString().endsWith("/games"_L1));
        QTRY_VERIFY(page()->property("folder").value<QObject *>()->property("count").toInt() > 0);
        QVERIFY(!form->property("shown").toBool());
    }

    void pagesRememberTheFocus()
    {
        open("power");
        key(Qt::Key_Right);
        auto *before = focus();
        QVERIFY(focusOnPage());
        open("fan");
        QVERIFY(focus() != before);
        open("power");
        QTRY_COMPARE(focus(), before);
    }

    void curveIsEditedAndTakenBack()
    {
        open("fan");
        key(Qt::Key_Right);
        key(Qt::Key_Return);
        key(Qt::Key_Up);
        key(Qt::Key_Return);
        QVERIFY(page()->property("dirty").toBool());
        // An unsaved curve survives a look at another page.
        open("monitor");
        open("fan");
        QVERIFY(page()->property("dirty").toBool());
        QMetaObject::invokeMethod(page(), "apply");
        QTRY_COMPARE(config().value(u"fan"_s).toMap().value(u"mode"_s).toString(), u"custom"_s);
        QVERIFY(!page()->property("dirty").toBool());

        open("history");
        QTRY_VERIFY(focusOnPage());
        key(Qt::Key_Return);
        QTRY_COMPARE(config().value(u"fan"_s).toMap().value(u"mode"_s).toString(), u"follow-profile"_s);
        // The entry can be taken back again without looking for it.
        QTRY_VERIFY(focusOnPage());
    }

    void everyQuickTapCounts()
    {
        open("clock");
        QTRY_VERIFY(!Daemon::instance()->boot().isEmpty());
        const int before = page()->property("arm").toInt();
        // The plus of the first row.
        const QPoint plus{958, 164};
        for (int i = 0; i < 6; ++i) {
            QTest::mouseClick(m_window, Qt::LeftButton, {}, plus);
        }
        QCOMPARE(page()->property("arm").toInt(), before + 6 * 50);
        QVERIFY(page()->property("different").toBool());
        // The deck reports once a second and must not overwrite that.
        QTest::qWait(1500);
        QCOMPARE(page()->property("arm").toInt(), before + 6 * 50);
        for (int i = 0; i < 6; ++i) {
            QTest::mouseClick(m_window, Qt::LeftButton, {}, {902, 164});
        }
        QVERIFY(!page()->property("different").toBool());
    }

    void programsComeAndGo()
    {
        const auto installed = [](const QString &id) {
            const auto apps = Daemon::instance()->apps();
            return std::any_of(apps.cbegin(), apps.cend(), [&id](const QVariant &app) {
                return app.toMap().value(u"id"_s) == id && app.toMap().value(u"installed"_s).toBool();
            });
        };
        const auto phase = [] { return Daemon::instance()->appStatus().value(u"phase"_s).toString(); };
        auto *box = item("confirm");

        open("catalog");
        QTRY_VERIFY(!Daemon::instance()->apps().isEmpty());
        QVERIFY(!installed(u"ppsspp"_s));
        page()->setProperty("group", u"games"_s);
        auto *sheet = below(page(), "sheet");
        const auto press = [this, sheet](const char *name) {
            auto *button = below(sheet, name);
            QTRY_VERIFY(button->isEnabled());
            button->forceActiveFocus();
            key(Qt::Key_Return);
        };
        const QPoint first{300, 220};
        QTRY_COMPARE(page()->property("rows").toList().value(1).toMap().value(u"cards"_s).toList().value(0).toMap().value(u"app"_s).toString(), u"ppsspp"_s);
        QTest::mouseClick(m_window, Qt::LeftButton, {}, first);
        QTRY_VERIFY(sheet->property("shown").toBool());
        QCOMPARE(sheet->property("wanted").toString(), u"ppsspp"_s);
        // The button has the focus, so Enter is enough.
        auto *action = below(sheet, "action");
        QTRY_VERIFY(action->hasActiveFocus());
        key(Qt::Key_Return);
        QTRY_COMPARE(phase(), u"installing"_s);
        // The way back leads to the card, then to the start page.
        key(Qt::Key_Escape);
        QTRY_VERIFY(!sheet->property("shown").toBool());
        QCOMPARE(route(), u"catalog"_s);
        // One job at a time: the next one waits, and all goes on behind other
        // pages.
        QTRY_VERIFY(sheet->property("opacity").toDouble() == 0);
        QTest::mouseClick(m_window, Qt::LeftButton, {}, {560, 220});
        QTRY_VERIFY(sheet->property("shown").toBool());
        press("action");
        QTRY_COMPARE(m_window->property("queue").toList().size(), 1);
        QVERIFY(!installed(u"retroarch"_s));
        open("monitor");
        QVERIFY(!m_window->property("jobNote").toString().isEmpty());
        QTRY_VERIFY_WITH_TIMEOUT(installed(u"ppsspp"_s), 10000);
        QTRY_VERIFY_WITH_TIMEOUT(installed(u"retroarch"_s), 15000);
        QVERIFY(m_window->property("queue").toList().isEmpty());
        QTRY_VERIFY(m_window->property("jobNote").toString().isEmpty());

        // Removing starts at "Cancel".
        open("catalog");
        QTRY_VERIFY(sheet->property("installed").toBool());
        press("remove");
        QTRY_VERIFY(box->property("shown").toBool());
        key(Qt::Key_Return);
        QTRY_VERIFY(!box->property("shown").toBool());
        QTest::qWait(200);
        QCOMPARE(phase(), u"idle"_s);
        key(Qt::Key_Escape);
        QTRY_VERIFY(!sheet->property("shown").toBool());
    }

    void findsProgramsBeyondTheCatalogue()
    {
        const auto phase = [] { return Daemon::instance()->appStatus().value(u"phase"_s).toString(); };
        const auto store = Store::create(nullptr, nullptr);
        auto *box = item("confirm");
        open("catalog");
        auto *sheet = below(page(), "sheet");
        const auto press = [this, sheet](const char *name) {
            auto *button = below(sheet, name);
            QTRY_VERIFY(button->isEnabled());
            button->forceActiveFocus();
            key(Qt::Key_Return);
        };
        // The same key as everywhere, but here it searches among programs.
        key(Qt::Key_Slash);
        type("sternw");
        QTRY_COMPARE(store->found().size(), 1);
        key(Qt::Key_Return);
        QTest::qWait(100);
        key(Qt::Key_Return);
        QTRY_VERIFY(sheet->property("shown").toBool());
        // Both have it, Debian comes first.
        QCOMPARE(sheet->property("sources").toList().size(), 2);
        QCOMPARE(sheet->property("wanted").toString(), u"apt:sternwarte"_s);
        QTRY_COMPARE(sheet->property("plan").toMap().value(u"disk"_s).toDouble(), 87e6);
        press("action");
        QTRY_COMPARE(phase(), u"installing"_s);
        QCOMPARE(m_window->property("jobNote").toString().contains("Sternwarte"_L1), true);
        QTRY_VERIFY_WITH_TIMEOUT(sheet->property("installed").toBool(), 10000);
        press("remove");
        QTRY_VERIFY(box->property("shown").toBool());
        key(Qt::Key_Right);
        key(Qt::Key_Return);
        QTRY_VERIFY_WITH_TIMEOUT(!sheet->property("installed").toBool() && phase() == u"idle"_s, 10000);
        key(Qt::Key_Escape);
        QTRY_VERIFY(!sheet->property("shown").toBool());
        // First out of the words, then out of the page.
        key(Qt::Key_Escape);
        QTRY_VERIFY(store->words().isEmpty());
        QCOMPARE(route(), u"catalog"_s);
        key(Qt::Key_Escape);
        QTRY_COMPARE(route(), u"start"_s);
    }

    void clearsOutWhatIsHardlyNeeded()
    {
        const auto daemon = Daemon::instance();
        const auto has = [daemon](const QString &id) {
            const auto all = daemon->programs();
            return std::any_of(all.cbegin(), all.cend(), [&id](const QVariant &p) { return p.toMap().value(u"id"_s) == id; });
        };
        const auto idle = [daemon] { return daemon->appStatus().value(u"phase"_s) == u"idle"_s; };
        const auto press = [this](const char *name) {
            auto *button = below(page(), name);
            button->forceActiveFocus();
            key(Qt::Key_Return);
        };
        auto *box = item("confirm");
        QTRY_VERIFY_WITH_TIMEOUT(idle(), 10000);
        open("tidy");
        QTRY_VERIFY(has(u"group:libreoffice"_s));
        QTRY_VERIFY(focusOnPage());
        QVERIFY(!below(page(), "uninstall")->isEnabled());
        // The largest is on top, a touch ticks it.
        QTest::mouseClick(m_window, Qt::LeftButton, {}, {200, 158});
        QTRY_COMPARE(page()->property("picked").toList().size(), 1);
        press("uninstall");
        QTRY_VERIFY(box->property("shown").toBool());
        // The keyboard starts at "Cancel".
        key(Qt::Key_Return);
        QTRY_VERIFY(!box->property("shown").toBool());
        QVERIFY(idle());
        press("uninstall");
        QTRY_VERIFY(box->property("shown").toBool());
        key(Qt::Key_Right);
        key(Qt::Key_Return);
        QTRY_VERIFY(!idle());
        QVERIFY(!m_window->property("jobNote").toString().isEmpty());
        QTRY_VERIFY_WITH_TIMEOUT(!has(u"group:libreoffice"_s), 10000);
        QTRY_VERIFY(focusOnPage());
        QVERIFY(page()->property("picked").toList().isEmpty());

        // The history brings it back.
        const auto change = daemon->journal().first().toMap();
        QCOMPARE(change.value(u"after"_s).toMap().value(u"key"_s).toString(), u"programs"_s);
        daemon->undo(change.value(u"id"_s).toLongLong());
        QTRY_VERIFY_WITH_TIMEOUT(has(u"group:libreoffice"_s), 10000);

        // What the deck needs stays, and it says so.
        QMetaObject::invokeMethod(page(), "toggle", Q_ARG(QString, u"apt:simulated-shell"_s));
        press("uninstall");
        QTRY_VERIFY(!page()->property("asking").toBool());
        QTest::qWait(100);
        QVERIFY(!box->property("shown").toBool());
        press("all");
        QTRY_VERIFY(page()->property("picked").toList().isEmpty());
        open("start");
    }

    void theSelfTestGoesThroughEverything()
    {
        auto *exam = item("exam");
        const auto answer = [exam](const char *text) {
            QMetaObject::invokeMethod(exam, "finish", Q_ARG(QVariant, QString::fromLatin1(text)));
        };
        const auto kind = [exam] { return exam->property("shown").toBool() ? exam->property("kind").toString() : QString(); };
        const auto outcome = [this](const QString &id) {
            return page()->property("answers").value<QJSValue>().property(id).property(u"outcome"_s).toString();
        };
        open("selftest");
        QTRY_VERIFY(focusOnPage());
        const auto profile = config().value(u"profile"_s);
        // Enter begins. The fan has no wire for its speed in the simulation.
        key(Qt::Key_Return);
        QTRY_VERIFY(page()->property("working").toBool());
        QTRY_COMPARE_WITH_TIMEOUT(kind(), u"question"_s, 30000);
        answer("yes");
        QTRY_COMPARE(outcome(u"fan"_s), u"passed"_s);
        QTRY_COMPARE_WITH_TIMEOUT(kind(), u"edges"_s, 40000);
        QCOMPARE(outcome(u"undo"_s), u"passed"_s);
        QCOMPARE(outcome(u"gamepad"_s), u"passed"_s);
        answer("no");

        // Five circles, then two fingers.
        QTRY_COMPARE(kind(), u"touch"_s);
        QTest::qWait(300);
        for (const QPoint &spot : {QPoint{72, 72}, {950, 74}, {952, 528}, {66, 530}, {512, 152}}) {
            QTest::mouseClick(m_window, Qt::LeftButton, {}, spot);
        }
        QTRY_VERIFY(exam->property("several").toBool());
        static auto *screen = QTest::createTouchDevice();
        QTest::touchEvent(m_window, screen).press(0, QPoint(300, 300), m_window).press(1, QPoint(600, 300), m_window);
        QTRY_COMPARE_WITH_TIMEOUT(outcome(u"touch"_s), u"passed"_s, 3000);
        QTest::touchEvent(m_window, screen).release(0, QPoint(300, 300), m_window).release(1, QPoint(600, 300), m_window);

        QTRY_COMPARE(kind(), u"keys"_s);
        QTest::qWait(200);
        for (const auto one : {Qt::Key_Up, Qt::Key_Down, Qt::Key_Left, Qt::Key_Right, Qt::Key_Return, Qt::Key_Space}) {
            key(one);
        }
        QTRY_COMPARE(outcome(u"keys"_s), u"passed"_s);
        QTRY_COMPARE(kind(), u"question"_s);
        answer("skip");
        QTRY_COMPARE(outcome(u"sound"_s), u"skipped"_s);
        QTRY_COMPARE(kind(), u"question"_s);
        answer("yes");
        QTRY_VERIFY(page()->property("finished").toBool());
        QCOMPARE(outcome(u"edges"_s), u"failed"_s);
        // Everything is the way it was.
        QTRY_COMPARE(config().value(u"profile"_s), profile);
        QVERIFY(!m_window->property("padShown").toBool());

        QSignalSpy reported(Exam::create(nullptr, nullptr), &Exam::reported);
        below(page(), "copy")->forceActiveFocus();
        key(Qt::Key_Return);
        QTRY_COMPARE(reported.size(), 1);
        const auto text = reported.first().at(1).toString();
        QVERIFY(text.contains("MHz, CPU "_L1));
        QVERIFY(text.count(u'\n') > 33);
        QFile::remove(reported.first().first().toString());

        // Leaving ends it.
        QMetaObject::invokeMethod(page(), "begin", Q_ARG(QVariant, QVariantList({u"time"_s, u"edges"_s})));
        open("start");
        QTest::qWait(300);
        QVERIFY(!exam->property("shown").toBool());
    }

    void programsCanBeFiltered()
    {
        open("apps");
        const auto found = [this] { return page()->property("found").toList().size(); };
        QTRY_VERIFY(found() >= 4);
        page()->setProperty("kind", u"games"_s);
        QCOMPARE(found(), 0);
        auto *search = page()->findChild<QObject *>(u"programSearch"_s);
        QVERIFY(search);
        search->setProperty("text", u"gam"_s);
        QCOMPARE(found(), 1);
        search->setProperty("text", u"no such program"_s);
        QCOMPARE(found(), 0);
        search->setProperty("text", QString());
        page()->setProperty("kind", QString());
        QTRY_VERIFY(found() >= 4);
        open("start");
    }

    void programsLeadToWhereTheyGo()
    {
        open("apps");
        QTRY_VERIFY(focusOnPage());
        key(Qt::Key_F);
        auto *menu = item("menuBox");
        QTRY_VERIFY(menu->property("shown").toBool());
        key(Qt::Key_Down);
        key(Qt::Key_Return);
        QTRY_COMPARE(route(), u"tidy"_s);
        // These come from the test and not from a package.
        QTRY_VERIFY(page()->property("wanted").toString().isEmpty());
        QVERIFY(page()->property("picked").toList().isEmpty());
        open("start");
    }

    void servicesCanBeSwitched()
    {
        const auto on = [](const QString &unit) {
            const auto all = Daemon::instance()->services();
            for (const auto &one : all) {
                if (one.toMap().value(u"unit"_s) == unit) {
                    return one.toMap().value(u"enabled"_s).toBool();
                }
            }
            return false;
        };
        open("services");
        QTRY_VERIFY(on(u"docker.service"_s));
        QTRY_VERIFY(focusOnPage());
        QTRY_VERIFY(focus()->property("on").isValid());
        // The first one is useful, but off.
        QVERIFY(!on(u"fstrim.timer"_s));
        key(Qt::Key_Return);
        QTRY_VERIFY(on(u"fstrim.timer"_s));
        QTRY_VERIFY(focusOnPage());
        open("start");
    }

    void areasOpenWhereTheUserLeftThem()
    {
        const auto middle = [this](const char *name) {
            auto *tab = below(m_window->contentItem(), name);
            return tab->mapToScene(QPointF(tab->width() / 2, tab->height() / 2)).toPoint();
        };
        const QPoint start = middle("tab-start");
        const QPoint system = middle("tab-system");
        open("history");
        QTest::mouseClick(m_window, Qt::LeftButton, {}, start);
        QTRY_COMPARE(route(), u"start"_s);
        QTest::qWait(400);
        QTest::mouseClick(m_window, Qt::LeftButton, {}, system);
        QTRY_COMPARE(route(), u"history"_s);
        QTest::qWait(400);
        QTest::mouseClick(m_window, Qt::LeftButton, {}, system);
        QTRY_COMPARE(route(), u"monitor"_s);
    }

    void quickMenuKeepsTheKeysToItself()
    {
        open("apps");
        QTRY_VERIFY(focusOnPage() || page()->findChild<QObject *>(u"none"_s) == nullptr);
        auto *before = focus();
        key(Qt::Key_M);
        auto *menu = item("quickMenu");
        QTRY_COMPARE(menu->property("progress").toReal(), 1.0);
        key(Qt::Key_Down, 12);
        QVERIFY(qobject_cast<QQuickItem *>(menu)->isAncestorOf(focus()));
        key(Qt::Key_Escape);
        QTRY_COMPARE(menu->property("progress").toReal(), 0.0);
        QCOMPARE(route(), u"apps"_s);
        QTRY_COMPARE(focus(), before);
    }

    void whatIsCoveredCannotBeTouched()
    {
        open("clock");
        const auto arm = [this] { return page()->property("arm").toInt(); };
        const int before = arm();
        const QPoint plus{958, 164};
        auto *menu = item("quickMenu");
        QMetaObject::invokeMethod(menu, "open");
        QTRY_COMPARE(menu->property("progress").toReal(), 1.0);
        QTest::mouseClick(m_window, Qt::LeftButton, {}, plus);
        QTest::qWait(100);
        QCOMPARE(arm(), before);
        QMetaObject::invokeMethod(menu, "close");
        QTRY_COMPARE(menu->property("progress").toReal(), 0.0);

        auto *box = item("confirm");
        QMetaObject::invokeMethod(box, "ask", Q_ARG(QString, u"?"_s), Q_ARG(QString, u"?"_s), Q_ARG(QString, u"!"_s),
                                  Q_ARG(QVariant, QVariant()), Q_ARG(QVariant, true));
        QTRY_COMPARE(box->property("opacity").toReal(), 1.0);
        QTest::mouseClick(m_window, Qt::LeftButton, {}, plus);
        QTRY_VERIFY(!box->property("shown").toBool());
        QCOMPARE(arm(), before);
    }

    void quickMenuFollowsTheFinger()
    {
        auto *menu = item("quickMenu");
        QTest::mousePress(m_window, Qt::LeftButton, {}, {1020, 300});
        for (int x = 1000; x >= 700; x -= 20) {
            QTest::mouseMove(m_window, {x, 300}, 10);
        }
        QVERIFY(menu->property("progress").toReal() > 0.5);
        QTest::mouseRelease(m_window, Qt::LeftButton, {}, {700, 300});
        QTRY_VERIFY(menu->property("shown").toBool());
        // Everything beside the sheet closes it.
        QTest::mouseClick(m_window, Qt::LeftButton, {}, {200, 300});
        QTRY_COMPARE(menu->property("progress").toReal(), 0.0);
    }

    void findingsCanBeFixed()
    {
        auto *daemon = Daemon::instance();
        const auto found = [daemon](const QString &kind) {
            const auto findings = daemon->assistant().value(u"report"_s).toMap().value(u"findings"_s).toList();
            return std::any_of(findings.cbegin(), findings.cend(),
                               [&kind](const QVariant &f) { return f.toMap().value(u"kind"_s) == kind; });
        };
        open("check");
        QTRY_VERIFY(found(u"unit-failed"_s));
        // The button of the first finding.
        QTRY_VERIFY(!daemon->checking());
        QTest::qWait(100);
        auto *fix = below(page(), "fix");
        QVERIFY(fix);
        fix->forceActiveFocus();
        key(Qt::Key_Return);
        QTRY_VERIFY(item("confirm")->property("shown").toBool());
        key(Qt::Key_Return);
        QTRY_VERIFY(!found(u"unit-failed"_s));
    }

    void theAssistantAsksBeforeItChanges()
    {
        auto *chat = Chat::create(nullptr, nullptr);
        QTRY_COMPARE(chat->state(), u"ready"_s);
        const auto fan = [] { return config().value(u"fan"_s).toMap().value(u"mode"_s).toString(); };
        const auto last = [chat] { return chat->messages().constLast().toMap(); };
        QCOMPARE(fan(), u"follow-profile"_s);
        open("chat");
        // Letters are letters here, M does not open the menu.
        QTRY_VERIFY(focusOnPage());
        for (const auto letter : {Qt::Key_H, Qt::Key_M}) {
            QTest::keyClick(m_window, letter);
        }
        QVERIFY(!item("quickMenu")->property("shown").toBool());
        QCOMPARE(focus()->property("text").toString(), u"hm"_s);
        key(Qt::Key_Return);
        QVERIFY(chat->busy());
        QCOMPARE(focus()->property("text").toString(), QString());

        // The suggestion shows up on every page.
        const auto waiting = [] {
            const auto all = Daemon::instance()->assistant().value(u"proposals"_s).toList();
            return !all.isEmpty() && all.constLast().toMap().value(u"state"_s) == u"waiting"_s;
        };
        QTRY_VERIFY_WITH_TIMEOUT(waiting(), 15000);
        open("monitor");
        QCOMPARE(fan(), u"follow-profile"_s);
        // Back where the button to stop would be below.
        open("chat");
        QTest::mouseClick(m_window, Qt::LeftButton, {}, {940, 517});
        QTRY_COMPARE(fan(), u"custom"_s);
        QTRY_VERIFY_WITH_TIMEOUT(!chat->busy(), 15000);
        QCOMPARE(last().value(u"who"_s).toString(), u"assistant"_s);
        QVERIFY(last().value(u"text"_s).toString().contains(u"Erledigt"_s));

        // The conversation goes on, and answers bring no pictures or HTML.
        chat->send(u"again"_s);
        QTRY_VERIFY_WITH_TIMEOUT(!chat->busy(), 15000);
        const auto text = last().value(u"text"_s).toString();
        QVERIFY2(text.contains(u"**gut**"_s) && !text.contains(u"!["_s) && !text.contains(u"<b>"_s), qPrintable(text));
    }

    void theTouchThatWakesDoesNothingElse()
    {
        open("power");
        auto *idle = Idle::create(nullptr, nullptr);
        const int before = idle->after();
        idle->setAfter(1);
        QTRY_VERIFY(idle->asleep());
        const QPoint start{180, 30};
        QTest::mouseClick(m_window, Qt::LeftButton, {}, start);
        QVERIFY(!idle->asleep());
        QTest::qWait(400);
        QCOMPARE(route(), u"power"_s);
        QTest::mouseClick(m_window, Qt::LeftButton, {}, start);
        QTRY_COMPARE(route(), u"start"_s);
        QTRY_VERIFY(idle->asleep());
        key(Qt::Key_Tab);
        QCOMPARE(route(), u"start"_s);
        idle->setAfter(before);
        QTest::qWait(400);
        key(Qt::Key_Tab);
        QTRY_VERIFY(route() != "start"_L1);
    }

    void aWrongPasswordIsAskedForAgain()
    {
        auto *network = Network::create(nullptr, nullptr);
        open("network");
        QTRY_VERIFY(!network->scanning());
        const auto target = network->networks().at(1).toMap();
        QVERIFY(!target.value(u"known"_s).toBool());
        QMetaObject::invokeMethod(below(page(), "wifiList"), "choose", Q_ARG(QVariant, target));
        auto *input = item("input");
        QTRY_VERIFY(input->property("shown").toBool());
        type("short");
        key(Qt::Key_Return);
        QVERIFY(input->property("shown").toBool());
        QVERIFY(!input->property("problem").toString().isEmpty());
        key(Qt::Key_Escape);
        QTRY_VERIFY(!input->property("shown").toBool());
        // The simulation refuses exactly one password.
        network->connectTo(target.value(u"name"_s).toString(), u"wrong"_s);
        QTRY_VERIFY(input->property("shown").toBool());
        type("long enough");
        key(Qt::Key_Return);
        QTRY_COMPARE(network->name(), target.value(u"name"_s).toString());
        QVERIFY(!input->property("shown").toBool());
    }

    void pinnedProgramsComeFirst()
    {
        auto *prefs = Prefs::create(nullptr, nullptr);
        open("start");
        const auto ids = [this] {
            QStringList all;
            const auto programs = page()->property("programs").toList();
            for (const auto &program : programs) {
                all << program.toMap().value(u"id"_s).toString();
            }
            return all;
        };
        // What was played comes before what was never used.
        QTRY_VERIFY(ids().first().startsWith("game:"_L1));
        prefs->setProperty("startGames", false);
        prefs->used(u"Beta"_s);
        QTRY_COMPARE(ids().first(), u"Beta"_s);
        prefs->pin(u"Gamma"_s, true);
        QTRY_COMPARE(ids().mid(0, 2), (QStringList{u"Gamma"_s, u"Beta"_s}));
        prefs->setProperty("startOrder", u"name"_s);
        QTRY_COMPARE(ids(), (QStringList{u"Gamma"_s, u"Alpha"_s, u"Beta"_s, u"Delta"_s}));
        prefs->pin(u"Gamma"_s, false);
        QTRY_COMPARE(ids().first(), u"Alpha"_s);
    }

    void theDesktopCanBeLeftOut()
    {
        open("settings");
        page()->setProperty("group", u"deck"_s);
        QTRY_COMPARE(Daemon::instance()->host().value(u"session"_s).toString(), u"plasma"_s);
        auto *choice = below(page(), "desktopSwitch");
        QVERIFY(choice);
        choice->forceActiveFocus();
        key(Qt::Key_Return);
        QTRY_COMPARE(Daemon::instance()->host().value(u"session"_s).toString(), u"pideck"_s);
        // Only counts from the next start on, so it offers one.
        QTRY_VERIFY(item("confirm")->property("shown").toBool());
        key(Qt::Key_Escape);
        QTRY_VERIFY(!item("confirm")->property("shown").toBool());
        choice->forceActiveFocus();
        key(Qt::Key_Return);
        QTRY_COMPARE(Daemon::instance()->host().value(u"session"_s).toString(), u"plasma"_s);
        QTRY_VERIFY(item("confirm")->property("shown").toBool());
        key(Qt::Key_Escape);
    }

    void theSearchLeadsEverywhere()
    {
        open("start");
        auto *search = item("search");
        const auto first = [search] {
            return search->property("entries").value<QJSValue>().property(0).property(u"label"_s).toString();
        };
        key(Qt::Key_F3);
        QVERIFY(search->property("shown").toBool());
        // Letters that mean something elsewhere only write here.
        type("monitor");
        QTRY_COMPARE(first(), u"Monitor"_s);
        QCOMPARE(route(), u"start"_s);
        key(Qt::Key_Return);
        QTRY_COMPARE(route(), u"monitor"_s);
        QVERIFY(!search->property("shown").toBool());

        key(Qt::Key_F3);
        type("6*7");
        QTRY_COMPARE(first(), u"= 42"_s);
        key(Qt::Key_Escape);
        QCOMPARE(route(), u"monitor"_s);

        // A setting is found by what it is good for.
        key(Qt::Key_F3);
        type("headphones");
        QTRY_VERIFY(!first().isEmpty());
        while (search->property("entries").value<QJSValue>().property(search->property("at").toInt()).property(u"kind"_s).toString()
               != "settings"_L1) {
            key(Qt::Key_Down);
        }
        key(Qt::Key_Return);
        QTRY_COMPARE(route(), u"settings"_s);
        QTRY_VERIFY(focusOnPage());
        open("start");
    }

    void theSearchStartsTimers()
    {
        auto *timers = Timers::create(nullptr, nullptr);
        auto *search = item("search");
        const auto first = [search](const QString &name) { return search->property("entries").value<QJSValue>().property(0).property(name).toVariant(); };
        key(Qt::Key_F3);
        type("timer 10 pizza");
        QTRY_COMPARE(first(u"kind"_s).toString(), u"timer"_s);
        QCOMPARE(first(u"value"_s).toMap().value(u"seconds"_s).toInt(), 600);
        key(Qt::Key_Return);
        QTRY_COMPARE(timers->list().size(), 1);
        QCOMPARE(timers->list().first().toMap().value(u"label"_s).toString(), u"pizza"_s);
        timers->stop(timers->list().first().toMap().value(u"id"_s).toInt());

        const QList<std::pair<const char *, int>> lengths{{"timer 1:30", 90}, {"timer 45s", 45}, {"timer 2h", 7200}, {"timer 20 min", 1200}};
        for (const auto &[text, seconds] : lengths) {
            key(Qt::Key_F3);
            type(text);
            QTRY_COMPARE(first(u"value"_s).toMap().value(u"seconds"_s).toInt(), seconds);
            key(Qt::Key_Escape);
        }
        key(Qt::Key_F3);
        type("alarm 7:15");
        QTRY_COMPARE(first(u"value"_s).toString(), u"07:15"_s);
        key(Qt::Key_Escape);
        key(Qt::Key_F3);
        type("alarm 25");
        QTest::qWait(100);
        QVERIFY(first(u"kind"_s).toString() != "alarm"_L1);
        key(Qt::Key_Escape);
        QVERIFY(!timers->alarm().value(u"on"_s).toBool());
    }

    void tilesCanBeChosen()
    {
        auto *prefs = Prefs::create(nullptr, nullptr);
        const auto tiles = [prefs] { return prefs->property("tiles").toStringList(); };
        open("settings");
        page()->setProperty("group", u"tiles"_s);
        QTRY_VERIFY(below(page(), "tile-wifi"));
        QVERIFY(tiles().isEmpty());
        below(page(), "tile-wifi")->forceActiveFocus();
        key(Qt::Key_Return);
        QTRY_COMPARE(tiles().size(), 8);
        QVERIFY(!tiles().contains(u"wifi"_s));
        QTRY_VERIFY(focusOnPage());
        below(page(), "tile-today")->forceActiveFocus();
        key(Qt::Key_Return);
        QTRY_COMPARE(tiles().value(8), u"today"_s);
        prefs->setProperty("tiles", QStringList());
        open("start");
    }

    void oneButtonSwitchesOnWhatMakesSense()
    {
        open("tweaks");
        QTRY_VERIFY(!Daemon::instance()->tweaks().isEmpty());
        QTRY_VERIFY(focusOnPage());
        const auto off = [] {
            int count = 0;
            const auto all = Daemon::instance()->tweaks().value(u"tweaks"_s).toList();
            for (const auto &one : all) {
                // The start screen is a matter of taste and has its place in the
                // settings. The firewall is only opened for those who ask.
                const auto tweak = one.toMap();
                const QStringList others{u"boot-logo"_s, u"login-screen"_s, u"phone-door"_s};
                count += tweak.value(u"on"_s).toBool() || others.contains(tweak.value(u"id"_s).toString()) ? 0 : 1;
            }
            return count;
        };
        QVERIFY(off() > 1);
        auto *button = below(page(), "optimise");
        QVERIFY(button && button->isVisible());
        button->forceActiveFocus();
        key(Qt::Key_Return);
        QTRY_COMPARE(off(), 0);
        const auto services = [] { return Daemon::instance()->tweaks().value(u"services"_s).toList(); };
        // Two programs that wait for the network, one switch for both.
        QCOMPARE(services().size(), 2);
        QTRY_VERIFY(!services().first().toMap().value(u"enabled"_s).toBool());
        QTRY_VERIFY(!services().last().toMap().value(u"enabled"_s).toBool());
        QTRY_VERIFY(!button->isVisible());
        // The button is gone, but the focus is not lost.
        QTRY_VERIFY(focusOnPage());
        open("start");
    }

    void switchingOffAsksFirst()
    {
        auto *menu = item("powerMenu");
        QSignalSpy refused(Session::create(nullptr, nullptr), &Session::failed);
        QMetaObject::invokeMethod(item("quickMenu"), "powerRequested");
        QTRY_VERIFY(menu->property("shown").toBool());
        key(Qt::Key_Escape);
        QTRY_VERIFY(!menu->property("shown").toBool());
        QCOMPARE(refused.size(), 0);
        QMetaObject::invokeMethod(item("quickMenu"), "powerRequested");
        QTRY_VERIFY(menu->property("shown").toBool());
        key(Qt::Key_Return);
        // The simulation does not switch anything off.
        QTRY_COMPARE(refused.size(), 1);
        QVERIFY(!menu->property("shown").toBool());
    }

    void doesNotLeaveInTheMiddleOfAnInstallation()
    {
        auto *daemon = Daemon::instance();
        auto *session = Session::create(nullptr, nullptr);
        auto *confirm = item("confirm");
        QSignalSpy refused(session, &Session::failed);
        QSignalSpy finished(daemon, &Daemon::appFinished);
        daemon->installApp(u"btop"_s);
        QTRY_VERIFY(session->property("held").toBool());
        session->powerOff();
        QTRY_VERIFY(confirm->property("shown").toBool());
        key(Qt::Key_Return);
        QTRY_VERIFY(!confirm->property("shown").toBool());
        QCOMPARE(m_window->property("wayOut").toString(), u"off"_s);
        QCOMPARE(refused.size(), 0);
        // The simulation does not switch anything off, but it tries to.
        QTRY_COMPARE_WITH_TIMEOUT(finished.size(), 1, 20'000);
        QTRY_COMPARE_WITH_TIMEOUT(refused.size(), 1, 5000);
        QCOMPARE(m_window->property("wayOut").toString(), QString());
    }

    void letsOtherDevicesIn()
    {
        auto *remote = Remote::create(nullptr, nullptr);
        auto *prefs = Prefs::create(nullptr, nullptr);
        open("remote");
        QVERIFY(!remote->ready() && remote->link().isEmpty());
        below(page(), "remote")->forceActiveFocus();
        key(Qt::Key_Return);
        QTRY_VERIFY(remote->ready());
        QCOMPARE(remote->address(), u"https://192.0.2.10:8476"_s);
        QVERIFY(remote->link().contains("/#k="_L1));
        auto *code = below(page(), "remoteCode");
        QTRY_VERIFY(code && code->isVisible());
        QCOMPARE(code->property("text").toString(), u"482 913"_s);

        // Whoever sits here is told, and it stays to be seen.
        QSignalSpy arrived(remote, &Remote::arrived);
        remote->take(R"({"visitors":[{"name":"Firefox - Linux","kind":"screen"}]})");
        QCOMPARE(arrived.size(), 1);
        QTRY_VERIFY(remote->watched());
        remote->take(R"({"visitors":[]})");
        QTRY_VERIFY(!remote->watched());
        remote->take(R"({"locked":30})");
        QCOMPARE(remote->locked(), 30);

        const auto before = remote->known().size();
        auto *forget = below(page(), "forget");
        QVERIFY(forget);
        forget->forceActiveFocus();
        key(Qt::Key_Return);
        QTRY_VERIFY(item("confirm")->property("shown").toBool());
        key(Qt::Key_Return);
        QTRY_COMPARE(remote->known().size(), before - 1);

        prefs->setProperty("remote", false);
        QTRY_VERIFY(!remote->ready() && remote->code().isEmpty());
    }

    void offersToRepairThePackages()
    {
        auto *daemon = Daemon::instance();
        auto *confirm = item("confirm");
        QSignalSpy repaired(daemon, &Daemon::repaired);
        Q_EMIT daemon->failed(u"upgrade"_s, u"Disorder"_s, u"packages are left unfinished"_s);
        QTRY_VERIFY(confirm->property("shown").toBool());
        QVERIFY(confirm->property("text").toString().contains("man-db"_L1));
        key(Qt::Key_Return);
        QTRY_COMPARE_WITH_TIMEOUT(repaired.size(), 1, 20'000);
        QCOMPARE(repaired.first().first().toString(), QString());
    }

    void tellsWhatIsNew()
    {
        const auto text = u"# Changes\n\nIntro.\n\n## 0.10.0\n\nTen.\n\n**First** part\n\n- one\n- `two` **three**\n\n## 0.9.0\n\nNine.\n\n- old\n"_s;
        const auto all = Session::news(text, {});
        QCOMPARE(all.size(), 2);
        QCOMPARE(all.first().toMap().value(u"title"_s).toString(), u"Ten"_s);
        const auto point = [&all](int at) { return all.first().toMap().value(u"points"_s).toList().value(at).toMap(); };
        QCOMPARE(point(0), (QVariantMap{{u"text"_s, u"First part"_s}, {u"head"_s, true}}));
        QCOMPARE(point(2), (QVariantMap{{u"text"_s, u"two three"_s}, {u"head"_s, false}}));
        QCOMPARE(Session::news(text, u"0.9.0"_s).size(), 1);
        QCOMPARE(Session::news(text, u"0.10.0"_s).size(), 0);
        // The real one belongs to this version.
        QCOMPARE(Session::news({}).first().toMap().value(u"version"_s).toString(), QStringLiteral(PIDECK_VERSION));

        open("updates");
        auto *button = below(page(), "showNews");
        QTRY_VERIFY(button && button->isVisible());
        button->forceActiveFocus();
        key(Qt::Key_Return);
        auto *news = below(m_window->contentItem(), "news");
        QTRY_VERIFY(news && news->property("shown").toBool());
        key(Qt::Key_Down);
        key(Qt::Key_Escape);
        QTRY_VERIFY(!news->property("shown").toBool());
        QTRY_VERIFY(focusOnPage());
    }

    void hidesWhatTheUserKnows()
    {
        open("check");
        auto *daemon = Daemon::create(nullptr, nullptr);
        QTRY_VERIFY(!daemon->findings().isEmpty());
        const auto count = daemon->findings().size();
        const auto first = daemon->findings().first().toMap();
        QTRY_VERIFY(below(page(), "hide"));
        daemon->hideFinding(first, true);
        QTRY_COMPARE(daemon->findings().size(), count - 1);
        QCOMPARE(daemon->hiddenFindings().size(), 1);
        auto *other = below(page(), "hiddenOnes");
        QTRY_VERIFY(other && other->isVisible());
        other->forceActiveFocus();
        key(Qt::Key_Return);
        QTRY_VERIFY(page()->property("hiddenOnes").toBool());
        daemon->hideFinding(first, false);
        QTRY_COMPARE(daemon->findings().size(), count);
        QTRY_VERIFY(!page()->property("hiddenOnes").toBool());
    }

    void theLookChanges()
    {
        auto *prefs = Prefs::create(nullptr, nullptr);
        const auto ground = [this] { return m_window->color().lightnessF(); };
        const auto was = prefs->property("background");
        open("start");
        QVERIFY(ground() < 0.2);
        // Another picture for the bright look, and letters that fit it.
        prefs->setProperty("background", u"daily"_s);
        for (const auto &look : {u"bright"_s, u"dark"_s}) {
            const bool bright = look == u"bright"_s;
            prefs->setProperty("look", look);
            QTRY_COMPARE(ground() > 0.8, bright);
            auto *ink = page()->property("ink").value<QObject *>();
            QVERIFY(ink);
            QCOMPARE(ink->property("text").value<QColor>().lightnessF() < 0.3, bright);
        }
        prefs->setProperty("background", was);
    }

    void questionsLieOnTopOfWhoAsks()
    {
        open("start");
        auto *today = qobject_cast<QQuickItem *>(item("today"));
        QMetaObject::invokeMethod(today, "open");
        auto *pencil = below(today, "placeButton");
        QTRY_VERIFY(pencil->isVisible() && today->opacity() > 0.99);
        const auto all = today->parentItem()->childItems();
        for (const auto *name : {"confirm", "menuBox", "form", "picker", "input", "timeBox", "search"}) {
            QVERIFY2(all.indexOf(qobject_cast<QQuickItem *>(item(name))) > all.indexOf(today), name);
        }
        QTest::mouseClick(m_window, Qt::LeftButton, {}, pencil->mapToScene(QPointF(pencil->width() / 2, pencil->height() / 2)).toPoint());
        QTRY_VERIFY(item("input")->property("shown").toBool());
        QTest::qWait(300);
        // The first only ends the question, the second leads back.
        key(Qt::Key_Escape);
        QVERIFY(!item("input")->property("shown").toBool() && today->property("shown").toBool());
        key(Qt::Key_Escape);
        QTRY_VERIFY(!today->property("shown").toBool());

        // The same question is among the settings.
        open("settings");
        page()->setProperty("group", u"deck"_s);
        QTRY_VERIFY(below(page(), "placeRow"));
        QMetaObject::invokeMethod(below(page(), "placeRow"), "requested");
        QTRY_VERIFY(item("input")->property("shown").toBool());
        key(Qt::Key_Escape);
        open("start");
    }

    void theExchangeSaysWhatKeepsThePhoneOut()
    {
        open("transfer");
        QTRY_VERIFY(page()->property("closed").toBool());
        auto *hurdle = below(page(), "hurdle");
        QTRY_VERIFY(hurdle->isVisible());
        QMetaObject::invokeMethod(below(page(), "remedy"), "clicked");
        QTRY_VERIFY(!page()->property("closed").toBool());
        QTRY_VERIFY(!hurdle->isVisible());
        open("start");
    }

    void buttonsOfAControllerCanBeChanged()
    {
        auto *prefs = Prefs::create(nullptr, nullptr);
        QQmlComponent peephole(&m_engine);
        peephole.setData("import QtQuick\nimport PiDeck\nQtObject { property var maps: ControllerMaps }", QUrl());
        const std::unique_ptr<QObject> view(peephole.create());
        auto *maps = view ? view->property("maps").value<QObject *>() : nullptr;
        QVERIFY(maps);
        const auto wanted = [maps](const QString &program, bool playing) {
            QVariant answer;
            QMetaObject::invokeMethod(maps, "wanted", Q_RETURN_ARG(QVariant, answer), Q_ARG(QString, program), Q_ARG(bool, playing));
            return (answer.canConvert<QJSValue>() ? answer.value<QJSValue>().toVariant() : answer).toMap();
        };
        // Nobody has changed anything: a mouse where there is no game.
        QCOMPARE(wanted(u"Alpha"_s, false).value(u"left"_s).toString(), u"pointer"_s);
        QVERIFY(wanted(u"Alpha"_s, true).isEmpty());
        QVERIFY(wanted(u"something.exe"_s, false).isEmpty());
        QVERIFY(wanted(QString(), false).isEmpty());

        open("settings");
        page()->setProperty("group", u"controller"_s);
        QTRY_VERIFY(below(page(), "gamesMap"));
        QMetaObject::invokeMethod(below(page(), "gamesMap"), "requested");
        auto *box = qobject_cast<QQuickItem *>(item("controllerBox"));
        QTRY_VERIFY(box->property("shown").toBool());
        QMetaObject::invokeMethod(box, "select", Q_ARG(QString, u"south"_s));
        QTRY_VERIFY(below(box, "choose")->isVisible());
        QMetaObject::invokeMethod(below(box, "choose"), "clicked");
        QTRY_VERIFY(item("picker")->property("shown").toBool());
        key(Qt::Key_Escape);
        QVERIFY(!item("picker")->property("shown").toBool() && box->property("shown").toBool());

        // The next key of the keyboard, whatever it usually does.
        QMetaObject::invokeMethod(below(box, "catch"), "clicked");
        QTRY_VERIFY(box->property("catching").toBool());
        QTest::keyClick(m_window, Qt::Key_C, Qt::ControlModifier);
        QTRY_VERIFY(!box->property("catching").toBool());
        QMetaObject::invokeMethod(box, "select", Q_ARG(QString, u"stick-right"_s));
        QMetaObject::invokeMethod(box, "assign", Q_ARG(QString, u"wheel"_s));
        const auto games = wanted(u"something.exe"_s, false);
        QCOMPARE(games.value(u"buttons"_s).toMap().value(u"south"_s).toString(), u"ctrl+c"_s);
        QCOMPARE(games.value(u"right"_s).toString(), u"wheel"_s);
        QCOMPARE(games.value(u"left"_s).toString(), u"same"_s);
        key(Qt::Key_Escape);
        QTRY_VERIFY(!box->property("shown").toBool());

        prefs->setProperty("controllerMouse", false);
        QVERIFY(wanted(u"Alpha"_s, false).isEmpty());
        prefs->setProperty("controllerMouse", true);
        prefs->setProperty("controllerMaps", QString());
        open("start");
    }

    void theSearchHandsOverToTheStore()
    {
        const auto store = Store::create(nullptr, nullptr);
        open("start");
        QMetaObject::invokeMethod(item("search"), "open");
        QTRY_VERIFY(item("search")->property("shown").toBool());
        type("sternw");
        QTest::qWait(300);
        key(Qt::Key_Return);
        QTRY_COMPARE(route(), u"catalog"_s);
        QTest::qWait(600);
        // Still in the field, so that Enter leads to the first one.
        QVERIFY(focus() && focus()->inherits("QQuickTextInput"));
        key(Qt::Key_Return);
        QTest::qWait(200);
        QCOMPARE(store->found().size(), 1);
        key(Qt::Key_Return);
        QTRY_VERIFY(below(page(), "sheet")->property("shown").toBool());
        key(Qt::Key_Escape, 2);
        QTRY_VERIFY(!below(page(), "sheet")->property("shown").toBool());
        open("start");
    }

    void signsAreFoundAndPutIn()
    {
        auto *box = item("signsBox");
        const auto prefs = Prefs::create(nullptr, nullptr);
        open("catalog");
        key(Qt::Key_Slash);
        QTRY_VERIFY(focus() && focus()->inherits("QQuickTextInput"));
        auto *writing = focus();
        type("ab");
        QMetaObject::invokeMethod(box, "open", Q_ARG(int, 0), Q_ARG(QQuickItem *, writing));
        QTRY_VERIFY(box->property("shown").toBool());
        QVERIFY(focus() != writing);
        type("unicorn");
        QTRY_COMPARE(box->property("signs").toList().size(), 1);
        key(Qt::Key_Return);
        QTRY_VERIFY(!box->property("shown").toBool());
        QTRY_COMPARE(writing->property("text").toString(), u"ab🦄"_s);
        QTest::qWait(300);
        QCOMPARE(focus(), writing);
        QCOMPARE(prefs->property("signs").toStringList(), QStringList{u"🦄"_s});

        // The last ones come first, Tab leads to the next group and the arrows
        // from sign to sign.
        QMetaObject::invokeMethod(box, "open", Q_ARG(int, 0), Q_ARG(QQuickItem *, writing));
        QCOMPARE(box->property("group").toString(), u"last"_s);
        key(Qt::Key_Tab);
        QCOMPARE(box->property("group").toString(), u"smileys"_s);
        key(Qt::Key_Down);
        key(Qt::Key_Right);
        QCOMPARE(box->property("at").toInt(), box->property("columns").toInt() + 1);
        key(Qt::Key_Escape);
        QTRY_VERIFY(!box->property("shown").toBool());
        QCOMPARE(writing->property("text").toString(), u"ab🦄"_s);
        prefs->setProperty("signs", QStringList());
        key(Qt::Key_Escape, 2);
        open("start");
    }

    void aPictureIsCutAndDrawnOn()
    {
        const QTemporaryDir directory;
        const auto path = directory.filePath(u"one.png"_s);
        QImage picture(800, 400, QImage::Format_RGB32);
        picture.fill(Qt::black);
        {
            // Lines as fine as writing.
            QPainter painter(&picture);
            for (int x = 400; x < 800; x += 4) {
                painter.fillRect(x, 0, 2, 400, Qt::white);
            }
        }
        QVERIFY(picture.save(path));

        open("start");
        auto *box = item("sketchBox");
        QMetaObject::invokeMethod(box, "open", Q_ARG(QString, path), Q_ARG(int, 0), Q_ARG(QVariant, false));
        auto *sketch = item("sketch");
        QTRY_VERIFY(sketch->property("ready").toBool());
        QTest::qWait(400);
        // Drags in the pixels of the picture.
        const auto drag = [&](QPointF from, QPointF to) {
            auto *view = qobject_cast<QQuickItem *>(sketch);
            const auto size = sketch->property("size").toSizeF();
            const qreal scale = std::min({view->width() / size.width(), view->height() / size.height(), 3.0});
            const QPointF corner((view->width() - size.width() * scale) / 2, (view->height() - size.height() * scale) / 2);
            const auto at = [&](QPointF point) { return view->mapToScene(corner + point * scale).toPoint(); };
            QTest::mousePress(m_window, Qt::LeftButton, {}, at(from));
            QTest::mouseMove(m_window, at((from + to) / 2));
            QTest::mouseMove(m_window, at(to));
            QTest::mouseRelease(m_window, Qt::LeftButton, {}, at(to));
        };
        sketch->setProperty("tool", u"hide"_s);
        drag({500, 100}, {700, 300});
        QTRY_COMPARE(sketch->property("steps").toInt(), 1);
        sketch->setProperty("tool", u"pen"_s);
        sketch->setProperty("ink", QColor(Qt::red));
        drag({100, 200}, {300, 200});
        QTRY_COMPARE(sketch->property("steps").toInt(), 2);
        // A tap cuts nothing off.
        sketch->setProperty("tool", u"cut"_s);
        drag({50, 50}, {52, 52});
        QCOMPARE(sketch->property("steps").toInt(), 2);
        drag({50, 50}, {750, 350});
        QTRY_COMPARE(sketch->property("steps").toInt(), 3);
        const auto cut = sketch->property("size").toSize();
        QVERIFY(qAbs(cut.width() - 700) <= 4 && qAbs(cut.height() - 300) <= 4);
        QMetaObject::invokeMethod(sketch, "undo");
        QCOMPARE(sketch->property("size").toSize(), QSize(800, 400));
        drag({50, 50}, {750, 350});

        QTRY_VERIFY(focusIn(box));
        key(Qt::Key_Return);
        QTRY_VERIFY(!box->property("shown").toBool());
        const QImage saved(path);
        QCOMPARE(saved.size(), cut);
        QVERIFY(saved.pixelColor(150, 150).red() > 200 && saved.pixelColor(150, 150).green() < 60);
        // What has been hidden cannot be told from grey any more.
        for (int x = 480; x < 620; ++x) {
            const int grey = saved.pixelColor(x, 150).red();
            QVERIFY2(grey > 90 && grey < 165, qPrintable(QString::number(grey)));
        }
        QCOMPARE(saved.pixelColor(400, 20).red() % 255, 0);
        QTRY_VERIFY(focusOnPage());

        // A photo of the user stays as it is.
        const auto photo = directory.filePath(u"photo.jpg"_s);
        QVERIFY(picture.save(photo));
        QMetaObject::invokeMethod(box, "open", Q_ARG(QString, photo), Q_ARG(int, 0), Q_ARG(QVariant, true));
        QTRY_VERIFY(sketch->property("ready").toBool());
        QTest::qWait(400);
        drag({50, 50}, {750, 350});
        QTRY_COMPARE(sketch->property("steps").toInt(), 1);
        key(Qt::Key_Return);
        QTRY_VERIFY(!box->property("shown").toBool());
        QCOMPARE(QImage(photo).size(), QSize(800, 400));
        QCOMPARE(QImage(directory.filePath(u"photo-2.png"_s)).size(), cut);
        QTRY_VERIFY(focusOnPage());
    }

    void everythingHasItsRoom()
    {
        QTranslator translator;
        QStringList faults;
        const auto look = [&](const QString &where) {
            QTest::qWait(300);
            QString two = covered();
            // Rows that change places pass each other.
            for (int i = 0; i < 5 && !two.isEmpty(); ++i) {
                QTest::qWait(400);
                two = covered();
            }
            if (!two.isEmpty()) {
                faults << where + u' ' + two;
            }
            // What names and findings need is not up to us.
            if (!QStringList{u"files"_s, u"processes"_s, u"selftest"_s, u"catalog"_s}.contains(route())) {
                QStringList cut;
                truncated(page(), cut);
                for (const auto &text : std::as_const(cut)) {
                    faults << where + u' ' + route() + u" is cut: "_s + text;
                }
            }
        };
        const auto pages = m_window->property("pages").toMap().keys();
        for (const auto &language : {u"en"_s, u"de"_s}) {
            if (language == "de"_L1) {
                QVERIFY(translator.load(u":/i18n/pideck_de.qm"_s));
                QCoreApplication::installTranslator(&translator);
                m_engine.retranslate();
            }
            for (const auto &name : pages) {
                open(name.toLatin1().constData());
                look(language);
                if (name == "settings"_L1) {
                    const auto groups = page()->property("groups").toList();
                    for (const auto &group : groups) {
                        const auto id = group.toMap().value(u"id"_s).toString();
                        page()->setProperty("group", id);
                        look(language + u' ' + id);
                    }
                }
            }
            open("start");
            for (const char *name : {"keysBox", "today", "signsBox"}) {
                auto *box = qobject_cast<QQuickItem *>(item(name));
                if (QLatin1StringView(name) == "signsBox"_L1) {
                    QMetaObject::invokeMethod(box, "open", Q_ARG(int, 0), Q_ARG(QQuickItem *, nullptr));
                } else {
                    QMetaObject::invokeMethod(box, "open");
                }
                QTest::qWait(300);
                QStringList cut;
                truncated(box, cut);
                for (const auto &text : std::as_const(cut)) {
                    faults << language + u' ' + QLatin1StringView(name) + u" is cut: "_s + text;
                }
                key(Qt::Key_Escape);
                QTest::qWait(300);
            }
        }
        QCoreApplication::removeTranslator(&translator);
        m_engine.retranslate();
        QCOMPARE(faults.join(u'\n'), QString());
        open("start");
    }

    void windowsProgramsNeedAnotherKernel()
    {
        open("windows");
        QTRY_VERIFY(focusOnPage());
        QMetaObject::invokeMethod(below(page(), "kernel"), "clicked");
        QTRY_VERIFY(item("confirm")->property("shown").toBool());
        key(Qt::Key_Escape);
        QTRY_VERIFY(!item("confirm")->property("shown").toBool());
        open("start");
    }

    void everySettingHasItsPlace()
    {
        open("settings");
        const auto groups = page()->property("groups").toList();
        QVERIFY(groups.size() >= 8);
        for (const auto &group : groups) {
            page()->setProperty("group", group.toMap().value(u"id"_s));
            QTest::qWait(60);
            QVERIFY(focusOnPage() || !focus() || focus()->activeFocusOnTab());
        }
    }
};

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    QGuiApplication::setApplicationName(u"pideck-shell"_s);
    ShellTest test;
    return QTest::qExec(&test, argc, argv);
}
#include "shell_test.moc"
