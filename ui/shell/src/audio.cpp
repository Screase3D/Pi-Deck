#include "audio.h"

#include "session.h"

#include <QCoreApplication>
#include <QQmlEngine>
#include <QRegularExpression>

using namespace Qt::StringLiterals;

namespace {
const auto sink = u"@DEFAULT_AUDIO_SINK@"_s;
}

Audio *Audio::create(QQmlEngine *, QJSEngine *)
{
    static auto *audio = new Audio(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(audio, QJSEngine::CppOwnership);
    return audio;
}

Audio::Audio(QObject *parent)
    : QObject(parent)
{
    if (Session::isSimulated()) {
        m_available = true;
        m_volume = 0.6;
        return;
    }
    m_tool.setProgram(u"wpctl"_s);
    connect(&m_tool, &QProcess::finished, this, [this](int code) {
        if (m_tool.arguments().first() == "get-volume"_L1) {
            if (code == 0) {
                read(QString::fromUtf8(m_tool.readAllStandardOutput()));
            } else if (m_available) {
                m_available = false;
                Q_EMIT changed();
            }
        }
        next();
    });
    refresh();
}

void Audio::read(const QString &answer)
{
    // "Volume: 0.45 [MUTED]"
    static const QRegularExpression pattern(u"Volume: ([0-9.]+)( \\[MUTED\\])?"_s);
    const auto match = pattern.match(answer);
    // A wish that is still on its way is newer than this answer.
    if (!match.hasMatch() || m_volumeWanted || m_muteWanted) {
        return;
    }
    const qreal volume = qBound(0.0, match.captured(1).toDouble(), 1.0);
    const bool muted = !match.captured(2).isEmpty();
    if (!m_available || !qFuzzyCompare(volume + 1, m_volume + 1) || muted != m_muted) {
        m_available = true;
        m_volume = volume;
        m_muted = muted;
        Q_EMIT changed();
    }
}

void Audio::next()
{
    if (m_tool.state() != QProcess::NotRunning) {
        return;
    }
    if (m_volumeWanted) {
        m_volumeWanted = false;
        m_tool.setArguments({u"set-volume"_s, sink, QString::number(m_volume, 'f', 2)});
    } else if (m_muteWanted) {
        m_muteWanted = false;
        m_tool.setArguments({u"set-mute"_s, sink, m_muted ? u"1"_s : u"0"_s});
    } else if (m_readWanted) {
        m_readWanted = false;
        m_tool.setArguments({u"get-volume"_s, sink});
    } else {
        return;
    }
    m_tool.start();
}

void Audio::refresh()
{
    if (!Session::isSimulated()) {
        m_readWanted = true;
        next();
    }
}

void Audio::setVolume(qreal volume)
{
    m_volume = qBound(0.0, volume, 1.0);
    m_volumeWanted = true;
    if (m_muted && m_volume > 0) {
        m_muted = false;
        m_muteWanted = true;
    }
    Q_EMIT changed();
    if (!Session::isSimulated()) {
        next();
    }
}

void Audio::setMuted(bool muted)
{
    if (muted == m_muted) {
        return;
    }
    m_muted = muted;
    m_muteWanted = true;
    Q_EMIT changed();
    if (!Session::isSimulated()) {
        next();
    }
}
