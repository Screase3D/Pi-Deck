// The camera at the ribbon cable or on USB. rpicam-vid delivers one JPEG after
// the other, rpicam-still takes the photos, ffmpeg packs videos. All of them
// are programs of their own, so nothing about cameras has to be built in.
#pragma once

#include <QElapsedTimer>
#include <QImage>
#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>
#include <optional>

class QJSEngine;
class QQmlEngine;

namespace camera {

struct Sensor
{
    int number = 0;
    QString name;
    QSize size;
};

/// What `--list-cameras` prints.
QList<Sensor> sensors(const QByteArray &text);

/// Takes the first whole picture out of a stream.
std::optional<QByteArray> nextFrame(QByteArray &stream);

/// `red` if there is hardly anything but red, `dark` if there is nothing.
QString trouble(const QImage &frame);

/// What the user has chosen, as rpicam-apps want to hear it.
QStringList options(const QVariantMap &setup);

/// Large enough for the screen of the deck, in the shape of the sensor.
QSize previewSize(QSize sensor);

/// `turn` in degrees, only 90 and 270 are left to do.
QStringList filmArguments(bool sound, int turn, const QString &path);

} // namespace camera

class Camera : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// `off`, `starting`, `live`, `photo` while one is taken, or what is
    /// wrong: `missing` programs, `none` plugged in, `busy`, `failed`.
    Q_PROPERTY(QString state READ state NOTIFY stateChanged)
    /// What the program said when it failed.
    Q_PROPERTY(QString problem READ problem NOTIFY stateChanged)
    /// Whether somebody wants to see something.
    Q_PROPERTY(bool wanted READ wanted WRITE setWanted NOTIFY wantedChanged)
    /// All that are plugged in, maps with `number` and `name`.
    Q_PROPERTY(QVariantList sensors READ sensors NOTIFY sensorsChanged)
    /// `number`, `ev`, `balance`, `zoom`, `turn` in degrees, `mirrored`.
    Q_PROPERTY(QVariantMap setup READ setup WRITE setSetup NOTIFY setupChanged)
    /// Width of the picture for a height of 1, before it is turned.
    Q_PROPERTY(qreal ratio READ ratio NOTIFY ratioChanged)
    /// See `camera::trouble`.
    Q_PROPERTY(QString hint READ hint NOTIFY hintChanged)
    Q_PROPERTY(bool filming READ filming NOTIFY filmChanged)
    Q_PROPERTY(int seconds READ seconds NOTIFY filmChanged)
    /// Photos and videos, the newest first. Maps with `path`, `url`, `video`
    /// and `picture`, which is something to show.
    Q_PROPERTY(QVariantList shots READ shots NOTIFY shotsChanged)

public:
    static Camera *create(QQmlEngine *, QJSEngine *);
    static Camera *instance() { return create(nullptr, nullptr); }
    ~Camera() override;

    QString state() const { return m_state; }
    QString problem() const { return m_problem; }
    bool wanted() const { return m_wanted; }
    void setWanted(bool wanted);
    QVariantList sensors() const;
    QVariantMap setup() const { return m_setup; }
    void setSetup(const QVariantMap &setup);
    qreal ratio() const { return m_ratio; }
    QString hint() const { return m_hint; }
    bool filming() const { return m_film.state() != QProcess::NotRunning; }
    int seconds() const { return filming() ? int(m_time.elapsed() / 1000) : 0; }
    QVariantList shots() const { return m_shots; }

    Q_INVOKABLE void takePhoto();
    Q_INVOKABLE void startVideo(bool sound);
    Q_INVOKABLE void stopFilm();
    /// Into the trash.
    Q_INVOKABLE void remove(const QString &path);
    Q_INVOKABLE void retry();

Q_SIGNALS:
    void stateChanged();
    void wantedChanged();
    void sensorsChanged();
    void setupChanged();
    void ratioChanged();
    void hintChanged();
    void filmChanged();
    void shotsChanged();
    void frame(const QImage &image);
    /// The moment the photo is taken.
    void flash();
    void taken(const QString &path);
    /// `ffmpeg` if that is not there, otherwise what went wrong.
    void failed(const QString &reason);

private:
    explicit Camera(QObject *parent);
    void look();
    void begin();
    void end();
    void enter(const QString &state, const QString &problem = {});
    void read();
    void show(const QByteArray &jpeg);
    void judge(const QImage &image);
    int turn() const;
    void turnPhoto();
    void done();
    void collect();
    void imagine();
    const camera::Sensor *sensor() const;

    QString m_state = QStringLiteral("off");
    QString m_problem;
    bool m_wanted = false;
    QList<camera::Sensor> m_sensors;
    QVariantMap m_setup;
    qreal m_ratio = 4.0 / 3;
    QString m_hint;
    /// How often in a row it looked like that.
    int m_doubts = 0;
    int m_shown = 0;

    QProcess m_list;
    QProcess m_stream;
    QProcess m_still;
    QProcess m_film;
    QByteArray m_buffer;
    QByteArray m_words;
    /// Something else was chosen, so it starts again when it has ended.
    bool m_again = false;
    bool m_photoDue = false;
    bool m_decoding = false;
    QTimer m_settle;

    QString m_path;
    bool m_sound = false;
    QElapsedTimer m_time;
    QTimer m_second;
    bool m_covered = false;

    QVariantList m_shots;
    QTimer m_imagination;
    int m_step = 0;
};
