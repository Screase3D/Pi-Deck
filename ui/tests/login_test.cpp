// The login screen with stand-ins for what SDDM hands over.
#include <QAbstractListModel>
#include <QDir>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQmlPropertyMap>
#include <QQuickItem>
#include <QQuickView>
#include <QStandardItemModel>
#include <QTest>

using namespace Qt::StringLiterals;

class Greeter : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool canPowerOff MEMBER m_can CONSTANT)
    Q_PROPERTY(bool canReboot MEMBER m_can CONSTANT)
    Q_PROPERTY(bool canSuspend MEMBER m_can CONSTANT)

public:
    using QObject::QObject;
    QStringList done;

public Q_SLOTS:
    void login(const QString &user, const QString &password, int session)
    {
        done << user + u'/' + password + u'/' + QString::number(session);
    }
    void powerOff() { done << u"off"_s; }
    void reboot() { done << u"restart"_s; }
    void suspend() { done << u"sleep"_s; }

Q_SIGNALS:
    void loginFailed();
    void loginSucceeded();
    void informationMessage(const QString &message);

private:
    bool m_can = true;
};

/// The models of SDDM know which entry was used last.
class Entries : public QStandardItemModel
{
    Q_OBJECT
    Q_PROPERTY(int lastIndex MEMBER m_last CONSTANT)

public:
    Entries(const QList<std::pair<QString, QString>> &entries, int last)
        : m_last(last)
    {
        for (const auto &[name, realName] : entries) {
            auto *item = new QStandardItem;
            item->setData(name, Qt::UserRole);
            item->setData(realName, Qt::UserRole + 1);
            appendRow(item);
        }
    }
    QHash<int, QByteArray> roleNames() const override
    {
        return {{Qt::UserRole, "name"}, {Qt::UserRole + 1, "realName"}};
    }

private:
    int m_last;
};

class LoginTest : public QObject
{
    Q_OBJECT

    Greeter m_greeter;
    Entries m_users{{{u"deck"_s, u"Pi Deck"_s}, {u"guest"_s, QString()}}, 0};
    Entries m_sessions{{{u"Pi-Deck"_s, {}}, {u"Plasma (Wayland)"_s, {}}, {u"LXQt"_s, {}}}, 1};
    QQmlPropertyMap m_config;
    QQmlPropertyMap m_keyboard;
    QQuickView m_view;

    QQuickItem *item(const char *name) const { return m_view.rootObject()->findChild<QQuickItem *>(QString::fromLatin1(name)); }
    QString text(const char *name) const { return item(name)->property("text").toString(); }
    void hit(const QQuickItem *target)
    {
        // Rows only arrange their buttons with the next picture.
        QTest::qWait(60);
        QTest::mouseClick(&m_view, Qt::LeftButton, {}, target->mapToScene({target->width() / 2, target->height() / 2}).toPoint());
    }
    static QQuickItem *key(QQuickItem *in, const QString &text)
    {
        const auto children = in->childItems();
        for (auto *child : children) {
            if (child->isVisible() && child->property("strong").isValid() && child->property("text").toString() == text) {
                return child;
            }
            if (auto *found = key(child, text)) {
                return found;
            }
        }
        return nullptr;
    }
    void type(const char *text)
    {
        for (; *text; ++text) {
            QTest::keyClick(&m_view, *text);
        }
    }
    /// For a look at it, only with PIDECK_LOGIN_PICTURES.
    void picture(const char *name)
    {
        const auto dir = qEnvironmentVariable("PIDECK_LOGIN_PICTURES");
        if (!dir.isEmpty()) {
            QTest::qWait(400);
            m_view.grabWindow().save(QDir(dir).filePath(QString::fromLatin1(name) + u".png"_s));
        }
    }

private Q_SLOTS:
    void initTestCase()
    {
        QLocale::setDefault(QLocale(qEnvironmentVariable("PIDECK_LOGIN_LANGUAGE", u"en_US"_s)));
        m_config.insert(u"background"_s, u"background.jpg"_s);
        m_keyboard.insert(u"capsLock"_s, false);
        auto *context = m_view.rootContext();
        context->setContextProperty(u"sddm"_s, &m_greeter);
        context->setContextProperty(u"userModel"_s, &m_users);
        context->setContextProperty(u"sessionModel"_s, &m_sessions);
        context->setContextProperty(u"config"_s, &m_config);
        context->setContextProperty(u"keyboard"_s, &m_keyboard);
        m_view.setResizeMode(QQuickView::SizeRootObjectToView);
        m_view.resize(1024, 600);
        QTest::failOnWarning(QRegularExpression(u"login/pideck"_s));
        m_view.setSource(QUrl::fromLocalFile(QStringLiteral(LOGIN_THEME "/Main.qml")));
        QCOMPARE(m_view.status(), QQuickView::Ready);
        // Everything is in its place before anybody sees it.
        QVERIFY(!item("pad")->property("visible").toBool());
        QCOMPARE(item("form")->y(), 128.0);
        m_view.show();
        m_view.requestActivate();
        QVERIFY(QTest::qWaitForWindowActive(&m_view));
        picture("login");
    }
    void init()
    {
        QTest::failOnWarning(QRegularExpression(u"login/pideck"_s));
        m_greeter.done.clear();
    }
    void cleanup() { picture(QTest::currentTestFunction()); }

    void aPasswordIsEnough()
    {
        type("geheim");
        QTest::keyClick(&m_view, Qt::Key_Return);
        QCOMPARE(m_greeter.done, QStringList{u"deck/geheim/1"_s});
        // Not twice.
        QTest::keyClick(&m_view, Qt::Key_Return);
        QCOMPARE(m_greeter.done.size(), 1);
    }

    void aWrongOneCanBeCorrected()
    {
        Q_EMIT m_greeter.loginFailed();
        QVERIFY(!text("message").isEmpty());
        QCOMPARE(text("password"), QString());
        type("x");
        QCOMPARE(text("password"), u"x"_s);
        QTest::keyClick(&m_view, Qt::Key_Backspace);
    }

    void itWorksWithoutAKeyboard()
    {
        // The field takes the focus back, only our own keyboard comes up.
        item("enter")->forceActiveFocus();
        hit(item("password"));
        QVERIFY(item("password")->hasActiveFocus());
        QVERIFY(!item("password")->property("activeFocusOnPress").toBool());
        hit(item("keys"));
        auto *pad = item("pad");
        QTRY_VERIFY(pad->isVisible());
        hit(key(pad, u"a"_s));
        hit(key(pad, u"#+="_s));
        hit(key(pad, u"%"_s));
        hit(key(pad, u"abc"_s));
        hit(key(pad, u"1"_s));
        QCOMPARE(text("password"), u"a%1"_s);
        picture("pad");
        hit(item("enter"));
        QCOMPARE(m_greeter.done, QStringList{u"deck/a%1/1"_s});
        Q_EMIT m_greeter.loginFailed();
        hit(item("keys"));
        QTRY_VERIFY(!pad->isVisible());
        // The form slides back.
        QTest::qWait(300);
    }

    void anotherSessionAndUser()
    {
        hit(item("session"));
        QTest::qWait(50);
        picture("sessions");
        auto *entry = key(m_view.rootObject(), u"LXQt"_s);
        QVERIFY(entry);
        hit(entry);
        QCOMPARE(text("session"), u"LXQt"_s);
        hit(item("nextUser"));
        type("b");
        QTest::keyClick(&m_view, Qt::Key_Return);
        QCOMPARE(m_greeter.done, QStringList{u"guest/b/2"_s});
        Q_EMIT m_greeter.loginFailed();
    }

    void theDeckCanBeSwitchedOff()
    {
        hit(item("off"));
        hit(item("restart"));
        QCOMPARE(m_greeter.done, (QStringList{u"off"_s, u"restart"_s}));
    }
};

QTEST_MAIN(LoginTest)
#include "login_test.moc"
