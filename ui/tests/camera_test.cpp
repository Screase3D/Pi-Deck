// The camera with stand-ins for rpicam-apps, see tests/bin.
#include "camera.h"

#include <QBuffer>
#include <QDir>
#include <QFileInfo>
#include <QSignalSpy>
#include <QStandardPaths>
#include <QTemporaryDir>
#include <QTest>

using namespace Qt::StringLiterals;

class CameraTest : public QObject
{
    Q_OBJECT

    QTemporaryDir m_home;

    static QImage plain(const QColor &color)
    {
        QImage image(64, 48, QImage::Format_RGB32);
        image.fill(color);
        return image;
    }

private Q_SLOTS:
    void initTestCase()
    {
        QVERIFY(m_home.isValid());
        qputenv("HOME", m_home.path().toUtf8());
        qputenv("XDG_CONFIG_HOME", m_home.filePath(u"config"_s).toUtf8());
        qputenv("XDG_CACHE_HOME", m_home.filePath(u"cache"_s).toUtf8());
        qputenv("PATH", QByteArray(STAND_INS ":") + qgetenv("PATH"));
        // For the trash.
        QVERIFY(QDir(m_home.path()).mkpath(u".local/share"_s));
    }

    void findsTheCameras()
    {
        const auto found = camera::sensors("Available cameras\n-----------------\n"
                                           "0 : ov5647 [2592x1944 10-bit GBRG] (/base/axi/pcie@1000120000/rp1/i2c@88000/ov5647@36)\n"
                                           "    Modes: 'SGBRG10_CSI2P' : 640x480 [58.92 fps - (16, 0)/2560x1920 crop]\n"
                                           "1 : HD Webcam [1280x720] (/base/scb/usb@1-1:1.0-046d:0825)\n");
        QCOMPARE(found.size(), 2);
        QCOMPARE(found[0].name, u"ov5647"_s);
        QCOMPARE(found[0].size, QSize(2592, 1944));
        QCOMPARE(found[1].number, 1);
        QCOMPARE(found[1].name, u"HD Webcam"_s);
        QVERIFY(camera::sensors("No cameras available!\n").isEmpty());
        QCOMPARE(camera::previewSize({2592, 1944}), QSize(1296, 972));
        QCOMPARE(camera::previewSize({4608, 2592}), QSize(1728, 972));
        QCOMPARE(camera::previewSize({640, 480}), QSize(640, 480));
    }

    void cutsTheStreamIntoPictures()
    {
        QByteArray stream("rest\xff\xd8one\xff\xd9\xff\xd8two");
        QCOMPARE(camera::nextFrame(stream), QByteArray("\xff\xd8one\xff\xd9"));
        QVERIFY(!camera::nextFrame(stream));
        stream += "!\xff";
        QVERIFY(!camera::nextFrame(stream));
        stream += "\xd9";
        QCOMPARE(camera::nextFrame(stream), QByteArray("\xff\xd8two!\xff\xd9"));
        QVERIFY(stream.isEmpty());
    }

    void seesThatSomethingIsWrong()
    {
        QCOMPARE(camera::trouble(plain(QColor(200, 30, 20))), u"red"_s);
        QCOMPARE(camera::trouble(plain(QColor(2, 1, 0))), u"dark"_s);
        // A sunset is no fault.
        QCOMPARE(camera::trouble(plain(QColor(220, 120, 60))), QString());
        QCOMPARE(camera::trouble(plain(QColor(90, 90, 90))), QString());
    }

    void turnsAndMirrors()
    {
        const auto options = [](int turn, bool mirrored) {
            return camera::options({{u"turn"_s, turn}, {u"mirrored"_s, mirrored}});
        };
        QVERIFY(options(0, false).isEmpty());
        QCOMPARE(options(0, true), QStringList{u"--hflip"_s});
        QCOMPARE(options(180, false), (QStringList{u"--hflip"_s, u"--vflip"_s}));
        QCOMPARE(options(180, true), QStringList{u"--vflip"_s});
        QVERIFY(options(90, false).isEmpty());
        QCOMPARE(camera::options({{u"zoom"_s, 2}, {u"ev"_s, 0.5}, {u"balance"_s, u"; rm -rf"_s}}),
                 (QStringList{u"--ev"_s, u"0.5"_s, u"--roi"_s, u"0.2500,0.2500,0.5000,0.5000"_s}));
        QVERIFY(camera::filmArguments(false, 90, u"x"_s).contains(u"transpose=clock"_s));
        QVERIFY(!camera::filmArguments(false, 180, u"x"_s).contains(u"-vf"_s));
    }

    void showsAndTakesPictures()
    {
        auto *camera = Camera::instance();
        QSignalSpy frames(camera, &Camera::frame);
        QSignalSpy taken(camera, &Camera::taken);
        QSignalSpy failed(camera, &Camera::failed);
        camera->setWanted(true);
        QTRY_COMPARE(camera->state(), u"live"_s);
        QTRY_VERIFY(frames.size() > 2);
        QCOMPARE(frames.last().first().value<QImage>().size(), QSize(64, 48));

        // On its side, because it is mounted that way.
        camera->setSetup({{u"turn"_s, 90}});
        camera->takePhoto();
        QCOMPARE(camera->state(), u"photo"_s);
        QTRY_COMPARE(taken.size(), 1);
        const auto path = taken.first().first().toString();
        QCOMPARE(QImage(path).size(), QSize(48, 64));
        QCOMPARE(camera->shots().size(), 1);
        // And on it goes.
        QTRY_COMPARE(camera->state(), u"live"_s);

        camera->startVideo(false);
        QTRY_VERIFY(camera->filming());
        QTest::qWait(300);
        camera->stopFilm();
        QTRY_COMPARE(taken.size(), 2);
        QVERIFY(QFileInfo(taken.last().first().toString()).size() > 1000);
        QCOMPARE(camera->shots().size(), 2);
        QVERIFY(QFileInfo::exists(camera->shots().first().toMap().value(u"picture"_s).toUrl().toLocalFile()));
        QVERIFY(failed.isEmpty());

        camera->remove(u"/etc/passwd"_s);
        QCOMPARE(camera->shots().size(), 2);
        camera->remove(path);
        QCOMPARE(camera->shots().size(), 1);
        QVERIFY(!QFileInfo::exists(path));

        camera->setWanted(false);
        QTRY_COMPARE(camera->state(), u"off"_s);
    }

    void saysWhatIsMissing()
    {
        qputenv("PIDECK_CAMERA", "none");
        auto *camera = Camera::instance();
        camera->setWanted(true);
        QTRY_COMPARE(camera->state(), u"none"_s);
        camera->retry();
        QTRY_COMPARE(camera->state(), u"starting"_s);
        QTRY_COMPARE(camera->state(), u"none"_s);
        qputenv("PIDECK_CAMERA", "busy");
        camera->retry();
        QTRY_COMPARE(camera->state(), u"busy"_s);
        qunsetenv("PIDECK_CAMERA");
        camera->retry();
        QTRY_COMPARE(camera->state(), u"live"_s);
        camera->setWanted(false);
    }
};

QTEST_GUILESS_MAIN(CameraTest)
#include "camera_test.moc"
