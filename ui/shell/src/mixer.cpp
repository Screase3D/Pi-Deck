#include "mixer.h"

#include "session.h"

#include <QCoreApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QQmlEngine>
#include <QThreadPool>
#include <algorithm>
#include <cmath>
#include <utility>

using namespace Qt::StringLiterals;

namespace {

QString kindOf(const QJsonObject &props, bool records)
{
    const auto name = props["node.name"_L1].toString();
    const auto form = props["device.form-factor"_L1].toString();
    if (form == "speaker"_L1 || form == "portable"_L1) {
        return u"sound"_s;
    }
    if (name.startsWith("bluez"_L1) || form.startsWith("head"_L1)) {
        return u"headphones"_s;
    }
    if (name.contains("hdmi"_L1, Qt::CaseInsensitive)) {
        return u"display"_s;
    }
    return records ? u"microphone"_s : u"sound"_s;
}

QString nameOf(const QJsonObject &props, std::initializer_list<QLatin1StringView> keys)
{
    for (const auto key : keys) {
        if (const auto text = props[key].toString(); !text.isEmpty()) {
            return text;
        }
    }
    return {};
}

} // namespace

Mixer *Mixer::create(QQmlEngine *, QJSEngine *)
{
    static auto *mixer = new Mixer(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(mixer, QJSEngine::CppOwnership);
    return mixer;
}

Mixer::Mixer(QObject *parent)
    : QObject(parent)
{
    if (Session::isSimulated()) {
        m_available = true;
        const auto one = [](int id, const QString &name, const QString &kind, qreal volume, bool chosen) {
            return QVariantMap{{u"id"_s, id}, {u"name"_s, name}, {u"kind"_s, kind}, {u"volume"_s, volume},
                               {u"muted"_s, false}, {u"chosen"_s, chosen}};
        };
        m_outputs = {one(1, u"HDMI 1"_s, u"display"_s, 0.6, true), one(2, u"Headphones"_s, u"headphones"_s, 0.4, false)};
        m_inputs = {one(3, u"USB microphone"_s, u"microphone"_s, 0.8, true)};
        m_programs = {one(4, u"Chromium"_s, u"sound"_s, 1, false), one(5, u"PPSSPP"_s, u"sound"_s, 0.7, false)};
        return;
    }
    m_look.setProgram(u"pw-dump"_s);
    connect(&m_look, &QProcess::finished, this, [this](int code) {
        if (code != 0) {
            take({});
            return;
        }
        // Some hundred kilobytes, too much for a moment between two frames.
        QThreadPool::globalInstance()->start([this, dump = m_look.readAllStandardOutput()] {
            const auto devices = parse(dump);
            QMetaObject::invokeMethod(this, [this, devices] { take(devices); });
        });
    });
    m_tool.setProgram(u"wpctl"_s);
    connect(&m_tool, &QProcess::finished, this, &Mixer::next);
    m_regular.setInterval(3000);
    connect(&m_regular, &QTimer::timeout, this, &Mixer::refresh);
    m_soon.setSingleShot(true);
    m_soon.setInterval(150);
    connect(&m_soon, &QTimer::timeout, this, &Mixer::refresh);
}

void Mixer::setWatching(bool watching)
{
    if (watching == m_watching) {
        return;
    }
    m_watching = watching;
    Q_EMIT watchingChanged();
    if (Session::isSimulated()) {
        return;
    }
    if (watching) {
        m_regular.start();
        refresh();
    } else {
        m_regular.stop();
    }
}

void Mixer::refresh()
{
    if (!Session::isSimulated() && m_look.state() == QProcess::NotRunning && m_wishes.isEmpty()) {
        m_stale = false;
        m_look.start();
    }
}

Mixer::Devices Mixer::parse(const QByteArray &dump)
{
    const auto objects = QJsonDocument::fromJson(dump).array();
    QHash<QString, QString> chosen;
    for (const auto &one : objects) {
        const auto object = one.toObject();
        if (object["props"_L1]["metadata.name"_L1].toString() != "default"_L1) {
            continue;
        }
        for (const auto &entry : object["metadata"_L1].toArray()) {
            chosen.insert(entry["key"_L1].toString(), entry["value"_L1]["name"_L1].toString());
        }
    }
    Devices devices;
    for (const auto &one : objects) {
        const auto info = one.toObject()["info"_L1].toObject();
        const auto props = info["props"_L1].toObject();
        const auto media = props["media.class"_L1].toString();
        const bool output = media == "Audio/Sink"_L1;
        const bool input = media == "Audio/Source"_L1;
        const bool program = media == "Stream/Output/Audio"_L1;
        if (!output && !input && !program) {
            continue;
        }
        QJsonObject state;
        for (const auto &param : info["params"_L1]["Props"_L1].toArray()) {
            if (param.toObject().contains("channelVolumes"_L1)) {
                state = param.toObject();
            }
        }
        const auto channels = state["channelVolumes"_L1].toArray();
        // A program that has not begun yet has none.
        qreal loudest = channels.isEmpty() ? 1 : 0;
        for (const auto &channel : channels) {
            loudest = qMax(loudest, channel.toDouble());
        }
        const auto name = program ? nameOf(props, {"application.name"_L1, "node.description"_L1, "node.name"_L1})
                                  : nameOf(props, {"node.description"_L1, "node.nick"_L1, "node.name"_L1});
        const auto key = output ? u"default.audio.sink"_s : u"default.audio.source"_s;
        QVariantMap found{
            {u"id"_s, one.toObject()["id"_L1].toInt()},
            {u"name"_s, name},
            {u"kind"_s, kindOf(props, !program && !output)},
            // The way it sounds to us, like in every other program.
            {u"volume"_s, std::round(std::cbrt(loudest) * 100) / 100},
            {u"muted"_s, state["mute"_L1].toBool()},
            {u"wireless"_s, props["node.name"_L1].toString().startsWith("bluez"_L1)},
            {u"chosen"_s, !program && chosen.value(key) == props["node.name"_L1].toString()},
        };
        (output ? devices.outputs : input ? devices.inputs : devices.programs) << found;
    }
    return devices;
}

void Mixer::take(const Devices &devices)
{
    if (m_stale || !m_wishes.isEmpty()) {
        m_soon.start();
        return;
    }
    const bool available = !devices.outputs.isEmpty();
    if (available != m_available || devices.outputs != m_outputs || devices.inputs != m_inputs
        || devices.programs != m_programs) {
        m_available = available;
        m_outputs = devices.outputs;
        m_inputs = devices.inputs;
        m_programs = devices.programs;
        Q_EMIT changed();
    }
    if (m_expected.isEmpty()) {
        return;
    }
    for (const auto &one : std::as_const(m_outputs)) {
        const auto output = one.toMap();
        if (output.value(u"wireless"_s).toBool() && output.value(u"name"_s) == m_expected) {
            const auto name = std::exchange(m_expected, {});
            if (!output.value(u"chosen"_s).toBool()) {
                choose(output.value(u"id"_s).toInt());
            }
            Q_EMIT moved(name);
            return;
        }
    }
    if (--m_patience <= 0) {
        Q_EMIT absent(std::exchange(m_expected, {}));
    } else {
        QTimer::singleShot(1000, this, &Mixer::refresh);
    }
}

void Mixer::expect(const QString &name)
{
    if (Session::isSimulated()) {
        return;
    }
    // Connected long before the sound server knows about it.
    m_expected = name;
    m_patience = 14;
    refresh();
}

void Mixer::choose(int id)
{
    for (auto *list : {&m_outputs, &m_inputs}) {
        const bool here = std::ranges::any_of(*list, [id](const QVariant &v) { return v.toMap().value(u"id"_s) == id; });
        for (auto &one : *list) {
            auto map = one.toMap();
            if (here) {
                map[u"chosen"_s] = map.value(u"id"_s) == id;
                one = map;
            }
        }
    }
    Q_EMIT changed();
    run({u"set-default"_s, QString::number(id)});
}

void Mixer::setVolume(int id, qreal volume)
{
    run({u"set-volume"_s, QString::number(id), QString::number(qBound(0.0, volume, 1.0), 'f', 2)});
}

void Mixer::setMuted(int id, bool muted)
{
    run({u"set-mute"_s, QString::number(id), muted ? u"1"_s : u"0"_s});
}

void Mixer::run(const QStringList &arguments)
{
    // The page shows it at once, the tool needs a moment.
    if (arguments.first() != "set-default"_L1) {
        const auto id = arguments.at(1).toInt();
        for (auto *list : {&m_outputs, &m_inputs, &m_programs}) {
            for (auto &one : *list) {
                auto map = one.toMap();
                if (map.value(u"id"_s) != id) {
                    continue;
                }
                if (arguments.first() == "set-volume"_L1) {
                    map[u"volume"_s] = arguments.at(2).toDouble();
                } else {
                    map[u"muted"_s] = arguments.at(2) == "1"_L1;
                }
                one = map;
            }
        }
        Q_EMIT changed();
    }
    if (Session::isSimulated()) {
        return;
    }
    m_stale = true;
    // While a slider moves only its last position counts.
    if (!m_wishes.isEmpty() && m_wishes.last().first() == arguments.first() && m_wishes.last().at(1) == arguments.at(1)) {
        m_wishes.last() = arguments;
    } else {
        m_wishes << arguments;
    }
    if (m_tool.state() == QProcess::NotRunning) {
        next();
    }
}

void Mixer::next()
{
    if (m_wishes.isEmpty()) {
        m_soon.start();
        return;
    }
    m_tool.setArguments(m_wishes.takeFirst());
    m_tool.start();
}
