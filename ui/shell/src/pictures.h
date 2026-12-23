// Pictures of the user for the background of the start page.
#pragma once

#include <QObject>
#include <QStringList>
#include <QUrl>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Pictures : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Names of the pictures that were added, the newest first.
    Q_PROPERTY(QStringList own READ own NOTIFY ownChanged)
    /// Maps with `url`, `name` and `folder`, the newest first.
    Q_PROPERTY(QVariantList found READ found NOTIFY foundChanged)
    Q_PROPERTY(bool looking READ looking NOTIFY foundChanged)

public:
    static Pictures *create(QQmlEngine *, QJSEngine *);
    QStringList own() const { return m_own; }
    QVariantList found() const { return m_found; }
    bool looking() const { return m_looking; }

    Q_INVOKABLE static QUrl url(const QString &name);
    /// Looks through the usual folders and connected storage.
    Q_INVOKABLE void look();
    /// Makes a copy in a fitting size, so that the original may go.
    Q_INVOKABLE void add(const QUrl &picture);
    Q_INVOKABLE void remove(const QString &name);

Q_SIGNALS:
    void ownChanged();
    void foundChanged();
    void added(const QString &name);
    void failed();

private:
    explicit Pictures(QObject *parent);
    void readOwn();

    QStringList m_own;
    QVariantList m_found;
    bool m_looking = false;
};
