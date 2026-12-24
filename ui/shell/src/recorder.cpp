#include "recorder.h"

#include "session.h"

#include <QCoreApplication>
#include <QDateTime>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QQmlEngine>
#include <QStandardPaths>
#include <csignal>

using namespace Qt::StringLiterals;

Recorder *Recorder::create(QQmlEngine *, QJSEngine *)
{
    static auto *recorder = new Recorder(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(recorder, QJSEngine::CppOwnership);
    return recorder;
}

Recorder::Recorder(QObject *parent)
    : QObject(parent)
{
    m_second.setInterval(1000);
    connect(&m_second, &QTimer::timeout, this, &Recorder::changed);
    m_process.setStandardOutputFile(QProcess::nullDevice());
    connect(&m_process, &QProcess::started, this, [this] {
        m_time.start();
        m_second.start();
        Q_EMIT changed();
        Q_EMIT started();
    });
    connect(&m_process, &QProcess::errorOccurred, this, [this](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart) {
            Q_EMIT failed(u"missing"_s);
        }
    });
    connect(&m_process, &QProcess::finished, this, [this] {
        m_second.stop();
        Q_EMIT changed();
        const auto words = QString::fromUtf8(m_process.readAllStandardError()).trimmed();
        if (!m_ending && m_sound && m_time.elapsed() < 4000) {
            // Better without sound than not at all.
            QFile::remove(m_path);
            begin(false);
        } else if (QFileInfo(m_path).size() > 1000) {
            Q_EMIT finished(m_path);
        } else {
            QFile::remove(m_path);
            Q_EMIT failed(words.section(u'\n', -1));
        }
    });
}

Recorder::~Recorder()
{
    if (running()) {
        m_process.disconnect(this);
        // Writes the end of the file, without it nothing could play it.
        ::kill(pid_t(m_process.processId()), SIGINT);
        m_process.waitForFinished(3000);
    }
}

QStringList Recorder::arguments(const QString &path, bool sound)
{
    // The Pi 5 has no hardware for this, so everything that costs time is off.
    QStringList arguments{u"--file"_s, path, u"--framerate"_s, u"30"_s, u"--codec"_s, u"libx264"_s, u"--pixel-format"_s, u"yuv420p"_s,
                          u"--codec-param"_s, u"preset=ultrafast"_s, u"--codec-param"_s, u"crf=24"_s};
    if (sound) {
        arguments << u"--audio=@DEFAULT_MONITOR@"_s;
    }
    return arguments;
}

void Recorder::begin(bool sound)
{
    m_sound = sound;
    m_ending = false;
    m_process.start(u"wf-recorder"_s, arguments(m_path, sound));
}

void Recorder::toggle()
{
    if (Session::isSimulated()) {
        return;
    }
    if (running()) {
        if (m_ending) {
            return;
        }
        m_ending = true;
        ::kill(pid_t(m_process.processId()), SIGINT);
        // It only notices with the next change on the screen, and then writes
        // the file but sometimes does not leave.
        Q_EMIT stopping();
        QTimer::singleShot(5000, this, [this, pid = m_process.processId()] {
            if (running() && m_process.processId() == pid) {
                m_process.kill();
            }
        });
        return;
    }
    const auto folder = QStandardPaths::writableLocation(QStandardPaths::MoviesLocation) + u'/' + tr("Recordings");
    QDir().mkpath(folder);
    m_path = folder + u'/' + QDateTime::currentDateTime().toString(u"yyyy-MM-dd_HH-mm-ss"_s) + u".mp4"_s;
    begin(true);
}
