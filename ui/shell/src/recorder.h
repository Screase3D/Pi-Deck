// Films the screen with wf-recorder, together with what can be heard.
#pragma once

#include <QElapsedTimer>
#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Recorder : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(bool running READ running NOTIFY changed)
    Q_PROPERTY(int seconds READ seconds NOTIFY changed)

public:
    static Recorder *create(QQmlEngine *, QJSEngine *);
    ~Recorder() override;
    bool running() const { return m_process.state() != QProcess::NotRunning; }
    int seconds() const { return running() ? int(m_time.elapsed() / 1000) : 0; }
    Q_INVOKABLE void toggle();
    static QStringList arguments(const QString &path, bool sound);

Q_SIGNALS:
    void changed();
    void started();
    /// Something has to change on the screen now, see `toggle`.
    void stopping();
    void finished(const QString &path);
    /// `missing` if the program is not there, otherwise what it said.
    void failed(const QString &reason);

private:
    explicit Recorder(QObject *parent);
    void begin(bool sound);

    QProcess m_process;
    QTimer m_second;
    QElapsedTimer m_time;
    QString m_path;
    bool m_sound = true;
    /// The user has asked for the end.
    bool m_ending = false;
};
