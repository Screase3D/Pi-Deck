// A conversation with Claude Code on this deck. It runs as a program of its
// own for each question and only gets the tools of `pideckctl mcp`: no shell,
// no files. The account is the user's own, Pi-Deck never sees it.
#pragma once

#include <QObject>
#include <QProcess>
#include <QString>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Chat : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// `unknown`, `missing`, `signed-out` or `ready`.
    Q_PROPERTY(QString state READ state NOTIFY stateChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY busyChanged)
    /// Maps with `who` (`user`, `assistant` or `error`) and `text`.
    Q_PROPERTY(QVariantList messages READ messages NOTIFY messagesChanged)
    /// What has arrived of the answer so far.
    Q_PROPERTY(QString answer READ answer NOTIFY answerChanged)
    /// Tool in use, without the name of the server.
    Q_PROPERTY(QString tool READ tool NOTIFY toolChanged)
    /// Alias of a model, empty for the one of the account.
    Q_PROPERTY(QString model MEMBER m_model NOTIFY modelChanged)

public:
    static Chat *create(QQmlEngine *, QJSEngine *);
    ~Chat() override;

    QString state() const { return m_state; }
    bool busy() const { return m_busy; }
    QVariantList messages() const { return m_messages; }
    QString answer() const { return m_answer; }
    QString tool() const { return m_tool; }

    /// Looks whether Claude Code is there and signed in.
    Q_INVOKABLE void refresh();
    Q_INVOKABLE void send(const QString &text);
    Q_INVOKABLE void stop();
    /// Forgets the conversation.
    Q_INVOKABLE void clear();
    /// Opens the sign-in of Claude Code in a terminal.
    Q_INVOKABLE void signIn();
    /// Opens a session that the phone can steer in a terminal.
    Q_INVOKABLE void openRemote();

Q_SIGNALS:
    void stateChanged();
    void busyChanged();
    void messagesChanged();
    void answerChanged();
    void toolChanged();
    void modelChanged();
    void failed(const QString &message);

private:
    explicit Chat(QObject *parent);
    void setState(const QString &state);
    void setBusy(bool busy);
    void setTool(const QString &tool);
    void add(const QString &who, const QString &text);
    void read();
    void take(const QJsonObject &event);
    void finish();
    void inTerminal(const QStringList &command);

    QProcess m_process;
    QByteArray m_buffer;
    QString m_state = QStringLiteral("unknown");
    QString m_session;
    QString m_model;
    QString m_answer;
    QString m_result;
    QString m_tool;
    QVariantList m_messages;
    bool m_busy = false;
    bool m_error = false;
    bool m_stopped = false;
};
