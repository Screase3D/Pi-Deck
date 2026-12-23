// Moves the focus with the arrow keys to whatever lies in that direction.
#pragma once

#include <QObject>
#include <QPointer>
#include <QQuickItem>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;
class QQuickWindow;

class Navigator : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// The last input came from the keyboard, so the focus has to be visible.
    Q_PROPERTY(bool keyboard READ keyboard NOTIFY keyboardChanged)

public:
    static Navigator *instance();
    static Navigator *create(QQmlEngine *, QJSEngine *);

    /// Watches the input of a window.
    void watch(QQuickWindow *window);
    bool keyboard() const { return m_keyboard; }

    /// `key` is one of the four arrow keys. Only items below `scope` count.
    Q_INVOKABLE bool move(QQuickItem *scope, int key);
    /// Focuses the first item below `scope`.
    Q_INVOKABLE bool enter(QQuickItem *scope);

Q_SIGNALS:
    void keyboardChanged();
    void tabPressed(bool back);

protected:
    bool eventFilter(QObject *watched, QEvent *event) override;

private:
    // Without a default constructor, or QML would create a second one.
    explicit Navigator(QObject *parent);
    void setKeyboard(bool keyboard);

    QPointer<QQuickWindow> m_window;
    bool m_keyboard = false;
};
