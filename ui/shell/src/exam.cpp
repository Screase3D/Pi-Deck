#include "exam.h"

#include "camera.h"
#include "session.h"

#include <QCoreApplication>
#include <QDateTime>
#include <QDir>
#include <QFile>
#include <QImage>
#include <QOpenGLContext>
#include <QOpenGLFunctions>
#include <QProcess>
#include <QSaveFile>
#include <QStandardPaths>
#include <QThreadPool>
#include <QUrl>
#include <QtEndian>
#include <QtMath>

#include <unistd.h>

using namespace Qt::StringLiterals;

namespace {

const QString padName = u"Pi-Deck touch buttons"_s;
/// More than that is a mistake somewhere.
constexpr int tooMuchMemory = 260;
constexpr qreal tooMuchCpu = 4;

QByteArray content(const QString &path)
{
    QFile file(path);
    return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
}

QVariantMap answer(const QString &id, const QString &outcome, const QString &reason = {}, const QString &facts = {})
{
    return {{u"id"_s, id}, {u"outcome"_s, outcome}, {u"reason"_s, reason}, {u"facts"_s, facts}};
}

QString scratch(const QString &name)
{
    const auto dir = QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation) + u"/pideck/exam"_s;
    QDir().mkpath(dir);
    return dir + u'/' + name;
}

struct Result
{
    bool good = false;
    QByteArray output;
    QByteArray errors;
};

Result start(const QString &program, const QStringList &arguments, int patience)
{
    QProcess process;
    process.setStandardInputFile(QProcess::nullDevice());
    process.start(program, arguments);
    if (!process.waitForFinished(patience)) {
        process.kill();
        process.waitForFinished(1000);
        return {};
    }
    return {process.exitStatus() == QProcess::NormalExit && process.exitCode() == 0, process.readAllStandardOutput(),
            process.readAllStandardError()};
}

QString lastLine(const QByteArray &text)
{
    const auto lines = QString::fromUtf8(text).split(u'\n', Qt::SkipEmptyParts);
    return lines.isEmpty() ? QString() : lines.last().trimmed().left(160);
}

QVariantMap own()
{
    const auto uptime = content(u"/proc/uptime"_s).split(' ').value(0).toDouble();
    QList<Exam::Load> all;
    const auto entries = QDir(u"/proc"_s).entryList(QDir::Dirs | QDir::NoDotAndDotDot);
    for (const auto &entry : entries) {
        const auto dir = u"/proc/"_s + entry;
        if (!entry.at(0).isDigit() || !content(dir + u"/comm"_s).startsWith("pideck")) {
            continue;
        }
        all << Exam::load(content(dir + u"/stat"_s), content(dir + u"/status"_s), uptime, sysconf(_SC_CLK_TCK));
    }
    return Exam::judge(all);
}

QVariantMap gamepad()
{
    // The helper of the session makes it, that takes a moment.
    for (int i = 0; i < 20; ++i) {
        if (Exam::inputs(content(u"/proc/bus/input/devices"_s)).contains(padName)) {
            return answer(u"gamepad"_s, u"passed"_s);
        }
        QThread::msleep(100);
    }
    const bool allowed = access("/dev/uinput", W_OK) == 0;
    return answer(u"gamepad"_s, u"failed"_s, allowed ? u"missing"_s : u"no-rights"_s, u"/dev/uinput"_s);
}

QVariantMap picture()
{
    const auto file = scratch(u"screen.png"_s);
    const auto done = start(u"grim"_s, {u"-s"_s, u"0.5"_s, file}, 8000);
    const QImage image(file);
    QFile::remove(file);
    if (!done.good || image.isNull()) {
        return answer(u"picture"_s, u"failed"_s, u"missing"_s, lastLine(done.errors));
    }
    return answer(u"picture"_s, u"passed"_s, {}, u"%1 × %2"_s.arg(image.width() * 2).arg(image.height() * 2));
}

QVariantMap sound()
{
    const auto file = scratch(u"tones.wav"_s);
    QFile out(file);
    if (!out.open(QIODevice::WriteOnly) || out.write(Exam::tones()) < 0) {
        return answer(u"sound"_s, u"failed"_s, u"missing"_s, file);
    }
    out.close();
    QString player;
    for (const auto &name : {u"pw-play"_s, u"paplay"_s, u"aplay"_s}) {
        if (player.isEmpty()) {
            player = QStandardPaths::findExecutable(name);
        }
    }
    if (player.isEmpty()) {
        return answer(u"sound"_s, u"failed"_s, u"missing"_s, u"pw-play"_s);
    }
    const auto done = start(player, {file}, 8000);
    QFile::remove(file);
    return done.good ? answer(u"sound"_s, u"ask"_s) : answer(u"sound"_s, u"failed"_s, u"silent"_s, lastLine(done.errors));
}

QVariantMap photo()
{
    const auto id = u"camera"_s;
    auto program = QStandardPaths::findExecutable(u"rpicam-still"_s);
    if (program.isEmpty()) {
        program = QStandardPaths::findExecutable(u"libcamera-still"_s);
    }
    if (program.isEmpty()) {
        return answer(id, u"skipped"_s, u"missing"_s, u"rpicam-apps"_s);
    }
    const auto listed = start(program, {u"--list-cameras"_s}, 10000);
    const auto sensors = camera::sensors(listed.output + listed.errors);
    if (sensors.isEmpty()) {
        return answer(id, u"skipped"_s, u"none"_s);
    }
    const auto file = scratch(u"photo.jpg"_s);
    QFile::remove(file);
    const auto size = camera::previewSize(sensors.first().size);
    const auto done = start(program,
                            {u"--nopreview"_s, u"--timeout"_s, u"1500"_s, u"--width"_s, QString::number(size.width()), u"--height"_s,
                             QString::number(size.height()), u"--output"_s, file},
                            20000);
    const QImage image(file);
    if (!done.good || image.isNull()) {
        return answer(id, u"failed"_s, u"broken"_s, lastLine(done.errors));
    }
    const auto facts = u"%1, %2 × %3"_s.arg(sensors.first().name).arg(image.width()).arg(image.height());
    if (const auto trouble = camera::trouble(image); !trouble.isEmpty()) {
        return answer(id, u"failed"_s, trouble, facts);
    }
    auto map = answer(id, u"ask"_s, {}, facts);
    // The name stays the same, the picture does not.
    auto url = QUrl::fromLocalFile(file);
    url.setFragment(QString::number(QDateTime::currentMSecsSinceEpoch()));
    map.insert(u"picture"_s, url);
    return map;
}

/// Nothing of this is there in the simulation.
QVariantMap pretended(const QString &id)
{
    QThread::msleep(150);
    if (id == "load"_L1) {
        return answer(id, u"passed"_s, {}, u"pideckd 12 MB 0,3 %, pideck-session 21 MB 0,1 %, pideck-shell 140 MB 2,8 %"_s);
    }
    if (id == "sound"_L1 || id == "camera"_L1) {
        return answer(id, u"ask"_s);
    }
    return answer(id, u"passed"_s);
}

} // namespace

Exam *Exam::create(QQmlEngine *, QJSEngine *)
{
    static auto *exam = new Exam(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(exam, QJSEngine::CppOwnership);
    return exam;
}

Exam::Exam(QObject *parent)
    : QObject(parent)
{
}

void Exam::tell(const QVariantMap &answer)
{
    QMetaObject::invokeMethod(this, [this, answer] { Q_EMIT answered(answer); });
}

void Exam::run(const QString &id)
{
    QThreadPool::globalInstance()->start([this, id] {
        if (Session::isSimulated()) {
            tell(pretended(id));
        } else if (id == "load"_L1) {
            tell(own());
        } else if (id == "gamepad"_L1) {
            tell(gamepad());
        } else if (id == "picture"_L1) {
            tell(picture());
        } else if (id == "sound"_L1) {
            tell(sound());
        } else if (id == "camera"_L1) {
            tell(photo());
        }
    });
}

void Exam::askRenderer(QQuickWindow *window)
{
    if (!window || window->rendererInterface()->graphicsApi() != QSGRendererInterface::OpenGL) {
        const bool software = window && window->rendererInterface()->graphicsApi() == QSGRendererInterface::Software;
        tell(answer(u"graphics"_s, u"passed"_s, {}, software ? u"Software"_s : u"Vulkan"_s));
        return;
    }
    // Only the thread that draws can ask the driver.
    connect(
        window, &QQuickWindow::beforeRendering, this,
        [this] {
            QString name;
            if (auto *context = QOpenGLContext::currentContext()) {
                name = QString::fromUtf8(reinterpret_cast<const char *>(context->functions()->glGetString(GL_RENDERER)));
            }
            tell(answer(u"graphics"_s, u"passed"_s, {}, name));
        },
        Qt::ConnectionType(Qt::DirectConnection | Qt::SingleShotConnection));
    window->update();
}

Exam::Load Exam::load(const QByteArray &stat, const QByteArray &status, qreal uptime, long ticks)
{
    Load found;
    // The name is in brackets and may hold anything.
    const auto from = stat.indexOf('(');
    const auto to = stat.lastIndexOf(')');
    found.name = QString::fromUtf8(stat.mid(from + 1, to - from - 1));
    const auto rest = stat.mid(to + 2).split(' ');
    const qreal used = rest.value(11).toDouble() + rest.value(12).toDouble();
    const qreal age = uptime - rest.value(19).toDouble() / qreal(ticks);
    found.cpu = age > 1 ? used / qreal(ticks) / age * 100 : 0;
    const auto lines = status.split('\n');
    for (const auto &line : lines) {
        if (line.startsWith("RssAnon:")) {
            found.memory = int(line.mid(8).simplified().split(' ').value(0).toLongLong() / 1024);
        }
    }
    return found;
}

QVariantMap Exam::judge(const QList<Load> &all)
{
    QStringList facts;
    int memory = 0;
    qreal cpu = 0;
    for (const auto &one : all) {
        facts << u"%1 %2 MB %L3 %"_s.arg(one.name).arg(one.memory).arg(one.cpu, 0, 'f', 1);
        memory += one.memory;
        // The interface may work, the others should rest.
        cpu += one.name == "pideck-shell"_L1 ? 0 : one.cpu;
    }
    const bool heavy = memory > tooMuchMemory || cpu > tooMuchCpu;
    return answer(u"load"_s, all.isEmpty() ? u"failed"_s : heavy ? u"doubt"_s : u"passed"_s, heavy ? u"heavy"_s : QString(),
                  facts.join(u", "_s));
}

QStringList Exam::inputs(const QByteArray &devices)
{
    QStringList names;
    const auto lines = devices.split('\n');
    for (const auto &line : lines) {
        if (line.startsWith("N: Name=\"")) {
            names << QString::fromUtf8(line.mid(9).chopped(1));
        }
    }
    return names;
}

QByteArray Exam::tones()
{
    constexpr int rate = 44100;
    struct Tone
    {
        qreal pitch;
        bool left;
        bool right;
    };
    QByteArray samples;
    for (const auto &tone : {Tone{523.25, true, false}, Tone{659.26, false, true}, Tone{783.99, true, true}}) {
        constexpr int length = rate * 45 / 100;
        for (int i = 0; i < length; ++i) {
            // Fades in and out, otherwise it would click.
            const qreal edge = qMin(1.0, qMin(i, length - i) / (rate * 0.03));
            const auto value = qint16(9000 * edge * qSin(2 * M_PI * tone.pitch * i / rate));
            for (const bool side : {tone.left, tone.right}) {
                const auto bytes = qToLittleEndian(side ? value : qint16(0));
                samples.append(reinterpret_cast<const char *>(&bytes), 2);
            }
        }
    }
    QByteArray head;
    const auto number = [&head](auto value) {
        const auto bytes = qToLittleEndian(value);
        head.append(reinterpret_cast<const char *>(&bytes), sizeof(bytes));
    };
    head += "RIFF";
    number(quint32(36 + samples.size()));
    head += "WAVEfmt ";
    number(quint32(16));
    number(quint16(1));
    number(quint16(2));
    number(quint32(rate));
    number(quint32(rate * 4));
    number(quint16(4));
    number(quint16(16));
    head += "data";
    number(quint32(samples.size()));
    return head + samples;
}

QString Exam::table(const QVariantList &rows, const QString &heading, const QString &facts)
{
    const auto plain = [](const QVariant &value) {
        auto text = value.toString().simplified();
        return text.replace(u'|', u"\\|"_s);
    };
    auto text = heading + u"\n\n"_s;
    text += u"| %1 | %2 | %3 |\n|---|---|---|\n"_s.arg(tr("Check"), tr("Result"), tr("Values"));
    for (const auto &row : rows) {
        const auto map = row.toMap();
        text += u"| %1 | %2 | %3 |\n"_s.arg(plain(map.value(u"title"_s)), plain(map.value(u"result"_s)), plain(map.value(u"facts"_s)));
    }
    return facts.isEmpty() ? text : text + u'\n' + facts + u'\n';
}

void Exam::report(const QVariantList &rows)
{
    const auto heading = u"# %1\n\nPi-Deck %2, %3"_s.arg(tr("Self test"), Session::create(nullptr, nullptr)->version(),
                                                         QDateTime::currentDateTime().toString(u"yyyy-MM-dd HH:mm"_s));
    QThreadPool::globalInstance()->start([this, rows, heading] {
        const auto doctor = Session::isSimulated() ? Result{} : start(u"pideckctl"_s, {u"doctor"_s}, 15000);
        const auto text = table(rows, heading, QString::fromUtf8(doctor.output).trimmed());
        const auto dir = QStandardPaths::writableLocation(QStandardPaths::DocumentsLocation);
        QDir().mkpath(dir);
        auto path = dir + u'/' + tr("Pi-Deck self test") + u".md"_s;
        QSaveFile file(path);
        if (!file.open(QIODevice::WriteOnly) || file.write(text.toUtf8()) < 0 || !file.commit()) {
            path.clear();
        }
        QMetaObject::invokeMethod(this, [this, path, text] { Q_EMIT reported(path, text); });
    });
}
