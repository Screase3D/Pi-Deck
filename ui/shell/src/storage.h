// Where the space goes: disks, the largest folders of the user and what only
// takes space.
#pragma once

#include <QObject>
#include <QString>
#include <QThreadPool>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>
#include <atomic>

class QJSEngine;
class QQmlEngine;

class Storage : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Maps with `name`, `path`, `kind` (`system`, `disk` or `network`), `total`
    /// and `free` in bytes.
    Q_PROPERTY(QVariantList volumes READ volumes NOTIFY changed)
    /// The largest things in the home directory. Maps with `name`, `path`,
    /// `folder` and `size`.
    Q_PROPERTY(QVariantList largest READ largest NOTIFY changed)
    Q_PROPERTY(bool counting READ counting NOTIFY changed)
    /// In bytes, -1 as long as nobody has counted.
    Q_PROPERTY(qreal trash READ trash NOTIFY changed)
    Q_PROPERTY(qreal thumbnails READ thumbnails NOTIFY changed)

public:
    static Storage *create(QQmlEngine *, QJSEngine *);
    ~Storage() override;
    QVariantList volumes() const { return m_volumes; }
    QVariantList largest() const { return m_largest; }
    bool counting() const { return m_counting; }
    qreal trash() const { return qreal(m_trash); }
    qreal thumbnails() const { return qreal(m_thumbnails); }
    Q_INVOKABLE void refresh();
    /// Cannot be taken back.
    Q_INVOKABLE void emptyTrash();
    Q_INVOKABLE void dropThumbnails();

    /// Bytes on the disk below a directory, links are not followed.
    static qint64 sizeOf(const QString &path, const std::atomic_bool *stop = nullptr);
    static QVariantList findVolumes();

Q_SIGNALS:
    void changed();
    void emptied();

private:
    explicit Storage(QObject *parent);

    QThreadPool m_worker;
    std::atomic_bool m_stop = false;
    QVariantList m_volumes;
    QVariantList m_largest;
    bool m_counting = false;
    qint64 m_trash = -1;
    qint64 m_thumbnails = -1;
};
