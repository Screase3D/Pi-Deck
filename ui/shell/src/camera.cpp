#include "camera.h"

#include "session.h"

#include <QCoreApplication>
#include <QCryptographicHash>
#include <QDateTime>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QPainter>
#include <QQmlEngine>
#include <QRegularExpression>
#include <QStandardPaths>
#include <QThreadPool>
#include <QTransform>
#include <QUrl>
#include <csignal>

using namespace Qt::StringLiterals;

namespace {

/// So many of them in a row before anything is said about it.
constexpr int sure = 5;
/// Something is wrong if this much waits to be written.
constexpr qint64 tooMuch = 60'000'000;

/// The programs had another name until 2023.
QString program(const QString &name)
{
    const auto now = QStandardPaths::findExecutable(u"rpicam-"_s + name);
    return now.isEmpty() ? QStandardPaths::findExecutable(u"libcamera-"_s + name) : now;
}

QString folder(QStandardPaths::StandardLocation place)
{
    return QStandardPaths::writableLocation(place) + u'/' + Camera::tr("Camera");
}

QString newFile(QStandardPaths::StandardLocation place, const QString &ending)
{
    const auto dir = folder(place);
    QDir().mkpath(dir);
    return dir + u'/' + QDateTime::currentDateTime().toString(u"yyyy-MM-dd_HH-mm-ss"_s) + ending;
}

/// The first picture of a video, to show it in the list.
QString cover(const QString &video)
{
    const auto dir = QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation) + u"/pideck/camera"_s;
    QDir().mkpath(dir);
    const auto name = QCryptographicHash::hash(video.toUtf8(), QCryptographicHash::Sha1).toHex();
    return dir + u'/' + QString::fromLatin1(name) + u".jpg"_s;
}

/// Lets a program write the end of its file or let go of the camera.
void finish(QProcess &process)
{
    if (process.state() == QProcess::NotRunning) {
        return;
    }
    process.disconnect();
    ::kill(pid_t(process.processId()), SIGINT);
    if (!process.waitForFinished(1500)) {
        process.kill();
        process.waitForFinished(500);
    }
}

} // namespace

QList<camera::Sensor> camera::sensors(const QByteArray &text)
{
    // 0 : ov5647 [2592x1944 10-bit GBRG] (/base/axi/pcie@1000120000/rp1/i2c@88000/ov5647@36)
    static const QRegularExpression line(u"^\\s*(\\d+)\\s*:\\s*(.+?)\\s+\\[(\\d+)x(\\d+)"_s, QRegularExpression::MultilineOption);
    QList<Sensor> found;
    auto matches = line.globalMatch(QString::fromUtf8(text));
    while (matches.hasNext()) {
        const auto match = matches.next();
        const QSize size(match.captured(3).toInt(), match.captured(4).toInt());
        if (size.width() > 0 && size.height() > 0) {
            found.append({match.captured(1).toInt(), match.captured(2), size});
        }
    }
    return found;
}

std::optional<QByteArray> camera::nextFrame(QByteArray &stream)
{
    // Inside of a picture these two bytes never follow each other.
    const auto end = stream.indexOf("\xff\xd9");
    if (end < 0) {
        return {};
    }
    const auto begin = stream.indexOf("\xff\xd8");
    std::optional<QByteArray> frame;
    if (begin >= 0 && begin < end) {
        frame = stream.mid(begin, end + 2 - begin);
    }
    stream.remove(0, end + 2);
    return frame;
}

QString camera::trouble(const QImage &frame)
{
    const auto small = frame.scaled(16, 12, Qt::IgnoreAspectRatio, Qt::SmoothTransformation).convertToFormat(QImage::Format_RGB32);
    qreal red = 0, green = 0, blue = 0;
    for (int y = 0; y < small.height(); ++y) {
        for (int x = 0; x < small.width(); ++x) {
            const auto pixel = small.pixel(x, y);
            red += qRed(pixel);
            green += qGreen(pixel);
            blue += qBlue(pixel);
        }
    }
    const int count = small.width() * small.height();
    red /= count, green /= count, blue /= count;
    if (qMax(red, qMax(green, blue)) < 6) {
        return u"dark"_s;
    }
    return red > 50 && red > 2.2 * qMax(green, blue) ? u"red"_s : QString();
}

QStringList camera::options(const QVariantMap &setup)
{
    QStringList list;
    if (const int number = setup.value(u"number"_s).toInt(); number > 0) {
        list << u"--camera"_s << QString::number(number);
    }
    if (const qreal ev = qBound(-3.0, setup.value(u"ev"_s).toReal(), 3.0); !qFuzzyIsNull(ev)) {
        list << u"--ev"_s << QString::number(ev);
    }
    static const QStringList balances{u"daylight"_s, u"cloudy"_s, u"tungsten"_s, u"fluorescent"_s, u"indoor"_s};
    if (const auto balance = setup.value(u"balance"_s).toString(); balances.contains(balance)) {
        list << u"--awb"_s << balance;
    }
    const bool over = setup.value(u"turn"_s).toInt() == 180;
    // Turning is both at once.
    if (over != setup.value(u"mirrored"_s).toBool()) {
        list << u"--hflip"_s;
    }
    if (over) {
        list << u"--vflip"_s;
    }
    if (const qreal zoom = qBound(1.0, setup.value(u"zoom"_s, 1).toReal(), 8.0); zoom > 1) {
        const qreal share = 1 / zoom;
        const auto text = [](qreal n) { return QString::number(n, 'f', 4); };
        list << u"--roi"_s << QStringList{text((1 - share) / 2), text((1 - share) / 2), text(share), text(share)}.join(u',');
    }
    return list;
}

QSize camera::previewSize(QSize sensor)
{
    // Even numbers, colours only come for two pixels at a time.
    const int height = qMin(972, sensor.height()) / 2 * 2;
    return {int(qreal(sensor.width()) / sensor.height() * height) / 2 * 2, height};
}

QStringList camera::filmArguments(bool sound, int turn, const QString &path)
{
    // The camera takes longer for a picture when it is dark, so the time of
    // each one counts.
    QStringList list{u"-hide_banner"_s, u"-loglevel"_s, u"error"_s, u"-y"_s, u"-use_wallclock_as_timestamps"_s, u"1"_s,
                     u"-f"_s, u"mjpeg"_s, u"-i"_s, u"pipe:0"_s};
    if (sound) {
        list << u"-f"_s << u"pulse"_s << u"-i"_s << u"default"_s << u"-c:a"_s << u"aac"_s << u"-shortest"_s;
    }
    if (turn == 90 || turn == 270) {
        list << u"-vf"_s << (turn == 90 ? u"transpose=clock"_s : u"transpose=cclock"_s);
    }
    // The Pi 5 has no hardware for this.
    return list << u"-r"_s << u"30"_s << u"-c:v"_s << u"libx264"_s << u"-preset"_s << u"ultrafast"_s << u"-crf"_s << u"23"_s
                << u"-pix_fmt"_s << u"yuv420p"_s << u"-movflags"_s << u"+faststart"_s << path;
}

Camera *Camera::create(QQmlEngine *, QJSEngine *)
{
    static auto *camera = new Camera(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(camera, QJSEngine::CppOwnership);
    return camera;
}

Camera::Camera(QObject *parent)
    : QObject(parent)
{
    connect(&m_list, &QProcess::finished, this, [this] {
        m_sensors = camera::sensors(m_list.readAllStandardOutput() + '\n' + m_list.readAllStandardError());
        Q_EMIT sensorsChanged();
        if (m_sensors.isEmpty()) {
            enter(u"none"_s);
        } else if (m_wanted) {
            begin();
        } else {
            enter(u"off"_s);
        }
    });

    connect(&m_stream, &QProcess::readyReadStandardOutput, this, &Camera::read);
    connect(&m_stream, &QProcess::readyReadStandardError, this, [this] {
        // It talks a lot, only the end matters.
        m_words = (m_words + m_stream.readAllStandardError()).right(4000);
    });
    connect(&m_stream, &QProcess::finished, this, [this] {
        m_buffer.clear();
        if (m_photoDue) {
            m_photoDue = false;
            const auto size = sensor() ? sensor()->size : QSize();
            m_path = newFile(QStandardPaths::PicturesLocation, u".jpg"_s);
            // Has to find the right exposure on its own again.
            QStringList arguments{u"--nopreview"_s, u"--timeout"_s, u"900"_s, u"--quality"_s, u"93"_s, u"--output"_s, m_path};
            if (!size.isEmpty()) {
                arguments << u"--width"_s << QString::number(size.width()) << u"--height"_s << QString::number(size.height());
            }
            m_still.start(program(u"still"_s), arguments + camera::options(m_setup));
        } else if (m_again || !m_wanted) {
            m_again = false;
            m_wanted ? begin() : enter(u"off"_s);
        } else {
            const auto words = QString::fromUtf8(m_words);
            const auto lines = words.split(u'\n', Qt::SkipEmptyParts);
            const bool busy = words.contains("in use by another process"_L1) || words.contains("Device or resource busy"_L1);
            enter(busy ? u"busy"_s : words.contains("no cameras available"_L1) ? u"none"_s : u"failed"_s,
                  lines.isEmpty() ? QString() : lines.last().trimmed());
            stopFilm();
        }
    });

    connect(&m_still, &QProcess::finished, this, [this](int code) {
        if (code == 0 && QFileInfo(m_path).size() > 0) {
            turnPhoto();
        } else {
            const auto lines = QString::fromUtf8(m_still.readAllStandardError()).split(u'\n', Qt::SkipEmptyParts);
            QFile::remove(m_path);
            Q_EMIT failed(lines.isEmpty() ? QString() : lines.last().trimmed());
        }
        m_wanted ? begin() : enter(u"off"_s);
    });

    connect(&m_film, &QProcess::started, this, [this] {
        m_time.start();
        m_second.start();
        Q_EMIT filmChanged();
    });
    connect(&m_film, &QProcess::finished, this, [this](int code) {
        m_second.stop();
        Q_EMIT filmChanged();
        const auto words = QString::fromUtf8(m_film.readAllStandardError()).trimmed();
        if (m_sound && code != 0 && m_time.elapsed() < 4000) {
            // Better without sound than not at all.
            startVideo(false);
        } else if (QFileInfo(m_path).size() > 1000) {
            done();
        } else {
            QFile::remove(m_path);
            Q_EMIT failed(words.section(u'\n', -1));
        }
    });
    m_second.setInterval(1000);
    connect(&m_second, &QTimer::timeout, this, &Camera::filmChanged);

    // Several changes at once start it only once.
    m_settle.setSingleShot(true);
    m_settle.setInterval(250);
    connect(&m_settle, &QTimer::timeout, this, [this] {
        if (m_stream.state() != QProcess::NotRunning && !m_photoDue) {
            m_again = true;
            ::kill(pid_t(m_stream.processId()), SIGINT);
        }
    });
    m_imagination.setInterval(66);
    connect(&m_imagination, &QTimer::timeout, this, &Camera::imagine);
    collect();
}

Camera::~Camera()
{
    if (m_film.state() != QProcess::NotRunning) {
        m_film.disconnect();
        m_film.closeWriteChannel();
        m_film.waitForFinished(4000);
    }
    finish(m_stream);
    finish(m_still);
    finish(m_list);
}

QVariantList Camera::sensors() const
{
    QVariantList list;
    for (const auto &one : m_sensors) {
        list << QVariantMap{{u"number"_s, one.number}, {u"name"_s, one.name}};
    }
    return list;
}

const camera::Sensor *Camera::sensor() const
{
    const int number = m_setup.value(u"number"_s).toInt();
    for (const auto &one : m_sensors) {
        if (one.number == number) {
            return &one;
        }
    }
    return m_sensors.isEmpty() ? nullptr : &m_sensors.first();
}

void Camera::setWanted(bool wanted)
{
    if (wanted == m_wanted) {
        return;
    }
    m_wanted = wanted;
    Q_EMIT wantedChanged();
    if (wanted) {
        collect();
        m_sensors.isEmpty() ? look() : begin();
    } else {
        end();
    }
}

void Camera::setSetup(const QVariantMap &setup)
{
    if (setup == m_setup) {
        return;
    }
    const bool other = camera::options(setup) != camera::options(m_setup);
    m_setup = setup;
    Q_EMIT setupChanged();
    if (other) {
        m_settle.start();
    }
}

void Camera::enter(const QString &state, const QString &problem)
{
    if (state != m_state || problem != m_problem) {
        m_state = state;
        m_problem = problem;
        Q_EMIT stateChanged();
    }
}

void Camera::look()
{
    if (Session::isSimulated()) {
        m_sensors = {{0, u"ov5647"_s, {2592, 1944}}};
        Q_EMIT sensorsChanged();
        begin();
        return;
    }
    const auto hello = program(u"hello"_s);
    if (hello.isEmpty()) {
        enter(u"missing"_s);
    } else if (m_list.state() == QProcess::NotRunning) {
        enter(u"starting"_s);
        m_list.start(hello, {u"--list-cameras"_s});
    }
}

void Camera::retry()
{
    if (m_stream.state() != QProcess::NotRunning || m_still.state() != QProcess::NotRunning) {
        return;
    }
    m_sensors.clear();
    if (m_wanted) {
        look();
    }
}

void Camera::begin()
{
    const auto *chosen = sensor();
    if (!chosen || m_stream.state() != QProcess::NotRunning || m_still.state() != QProcess::NotRunning) {
        return;
    }
    const auto size = camera::previewSize(chosen->size);
    if (const qreal ratio = qreal(size.width()) / size.height(); !qFuzzyCompare(ratio, m_ratio)) {
        m_ratio = ratio;
        Q_EMIT ratioChanged();
    }
    enter(u"starting"_s);
    m_words.clear();
    m_buffer.clear();
    m_doubts = 0;
    if (Session::isSimulated()) {
        m_imagination.start();
        return;
    }
    m_stream.start(program(u"vid"_s),
                   QStringList{u"--nopreview"_s, u"--timeout"_s, u"0"_s, u"--codec"_s, u"mjpeg"_s, u"--quality"_s, u"80"_s, u"--flush"_s,
                               u"--framerate"_s, u"30"_s, u"--width"_s, QString::number(size.width()), u"--height"_s,
                               QString::number(size.height()), u"--output"_s, u"-"_s}
                       + camera::options(m_setup));
}

void Camera::end()
{
    stopFilm();
    m_imagination.stop();
    if (m_stream.state() != QProcess::NotRunning) {
        ::kill(pid_t(m_stream.processId()), SIGINT);
    } else if (m_still.state() == QProcess::NotRunning) {
        enter(u"off"_s);
    }
}

void Camera::read()
{
    m_buffer += m_stream.readAllStandardOutput();
    while (auto jpeg = camera::nextFrame(m_buffer)) {
        show(*jpeg);
    }
    if (m_buffer.size() > 20'000'000) {
        // That is no picture.
        m_buffer.clear();
    }
}

void Camera::show(const QByteArray &jpeg)
{
    if (m_state == "starting"_L1) {
        enter(u"live"_s);
    }
    if (filming() && m_film.bytesToWrite() < tooMuch) {
        m_film.write(jpeg);
        if (!m_covered) {
            m_covered = true;
            QFile file(cover(m_path));
            if (file.open(QIODevice::WriteOnly)) {
                file.write(jpeg);
            }
        }
    }
    // Whatever comes meanwhile is only for the film.
    if (m_decoding) {
        return;
    }
    m_decoding = true;
    QThreadPool::globalInstance()->start([this, jpeg] {
        const auto image = QImage::fromData(jpeg, "JPG").convertToFormat(QImage::Format_RGB32);
        QMetaObject::invokeMethod(this, [this, image] {
            m_decoding = false;
            if (!image.isNull() && m_wanted) {
                judge(image);
                Q_EMIT frame(image);
            }
        });
    });
}

void Camera::judge(const QImage &image)
{
    if (++m_shown % 15 != 0) {
        return;
    }
    const auto now = camera::trouble(image);
    if (now == m_hint) {
        m_doubts = 0;
    } else if (++m_doubts >= sure) {
        m_doubts = 0;
        m_hint = now;
        Q_EMIT hintChanged();
    }
}

void Camera::takePhoto()
{
    if (m_state != "live"_L1 || filming()) {
        return;
    }
    Q_EMIT flash();
    if (Session::isSimulated()) {
        return;
    }
    // Only one program at a time can use the camera.
    enter(u"photo"_s);
    m_photoDue = true;
    ::kill(pid_t(m_stream.processId()), SIGINT);
}

void Camera::startVideo(bool sound)
{
    if (m_state != "live"_L1 || filming() || Session::isSimulated()) {
        return;
    }
    const auto ffmpeg = QStandardPaths::findExecutable(u"ffmpeg"_s);
    if (ffmpeg.isEmpty()) {
        Q_EMIT failed(u"ffmpeg"_s);
        return;
    }
    m_sound = sound;
    m_covered = false;
    m_path = newFile(QStandardPaths::MoviesLocation, u".mp4"_s);
    m_film.start(ffmpeg, camera::filmArguments(sound, turn(), m_path));
}

void Camera::stopFilm()
{
    if (filming()) {
        // It writes the rest and ends on its own.
        m_film.closeWriteChannel();
    }
}

int Camera::turn() const
{
    return m_setup.value(u"turn"_s).toInt();
}

/// The camera itself only turns by 180 degrees.
void Camera::turnPhoto()
{
    if (turn() % 180 == 0) {
        done();
        return;
    }
    QThreadPool::globalInstance()->start([this, path = m_path, degrees = turn()] {
        const QImage photo(path);
        if (!photo.isNull()) {
            photo.transformed(QTransform().rotate(degrees)).save(path, "JPG", 93);
        }
        QMetaObject::invokeMethod(this, &Camera::done);
    });
}

void Camera::done()
{
    Q_EMIT taken(m_path);
    collect();
}

void Camera::remove(const QString &path)
{
    // Only what is in the list.
    for (const auto &shot : std::as_const(m_shots)) {
        if (shot.toMap().value(u"path"_s) == path) {
            QFile::moveToTrash(path);
            QFile::remove(cover(path));
            collect();
            return;
        }
    }
}

void Camera::collect()
{
    QFileInfoList files;
    for (const auto place : {QStandardPaths::PicturesLocation, QStandardPaths::MoviesLocation}) {
        files += QDir(folder(place)).entryInfoList({u"*.jpg"_s, u"*.mp4"_s}, QDir::Files);
    }
    std::sort(files.begin(), files.end(), [](const auto &a, const auto &b) { return a.lastModified() > b.lastModified(); });
    m_shots.clear();
    for (const auto &file : std::as_const(files)) {
        const auto path = file.absoluteFilePath();
        const bool video = file.suffix() == "mp4"_L1;
        m_shots << QVariantMap{{u"path"_s, path},
                               {u"url"_s, QUrl::fromLocalFile(path)},
                               {u"video"_s, video},
                               {u"picture"_s, QUrl::fromLocalFile(video ? cover(path) : path)}};
    }
    Q_EMIT shotsChanged();
}

/// Something that moves, for trying it out without a camera.
void Camera::imagine()
{
    static const QImage scene(u":/images/lighthouse.jpg"_s);
    const int height = scene.height() - 60;
    const int width = qRound(height * m_ratio);
    const int room = scene.width() - width;
    // Back and forth.
    const int at = ++m_step % (2 * room);
    enter(u"live"_s);
    Q_EMIT frame(scene.copy(at < room ? at : 2 * room - at, 30, width, height));
}
