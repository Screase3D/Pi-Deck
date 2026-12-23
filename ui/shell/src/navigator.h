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
    /// What the user can reach: a dialog while there is one, otherwise all.
    Q_PROPERTY(QQuickItem *scope MEMBER m_scope NOTIFY scopeChanged)
    /// Lists scroll to the focused item instead of jumping there.
    Q_PROPERTY(bool smooth MEMBER m_smooth NOTIFY smoothChanged)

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
    /// The closest list or scroll area around an item.
    Q_INVOKABLE QQuickItem *scrollArea(const QQuickItem *item) const;
    /// Whether an item is not covered by a dialog.
    Q_INVOKABLE bool reaches(const QQuickItem *item) const;
    Q_INVOKABLE bool contains(const QQuickItem *scope, const QQuickItem *item) const;

Q_SIGNALS:
    void keyboardChanged();
    void smoothChanged();
    void scopeChanged();
    void tabPressed(bool back);

protected:
    bool eventFilter(QObject *watched, QEvent *event) override;

private:
    // Without a default constructor, or QML would create a second one.
    explicit Navigator(QObject *parent);
    void setKeyboard(bool keyboard);
    void focus(QQuickItem *item);
    void reveal(QQuickItem *item);
    void scroll(QQuickItem *area, const char *axis, qreal start, qreal end, qreal size);

    QPointer<QQuickWindow> m_window;
    QQuickItem *m_scope = nullptr;
    bool m_keyboard = false;
    bool m_smooth = true;
};
