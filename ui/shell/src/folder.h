// The content of a directory as a list for the interface.
#pragma once

#include <QAbstractListModel>
#include <QDateTime>
#include <QFileInfo>
#include <QFileSystemWatcher>
#include <QSet>
#include <QTimer>
#include <QtQml/qqmlregistration.h>

class Folder : public QAbstractListModel
{
    Q_OBJECT
    QML_ELEMENT
    /// `trash:/` shows what was thrown away.
    Q_PROPERTY(QString path READ path WRITE setPath NOTIFY pathChanged)
    Q_PROPERTY(bool trash READ isTrash NOTIFY pathChanged)
    Q_PROPERTY(int count READ count NOTIFY listed)
    Q_PROPERTY(bool loading READ loading NOTIFY loadingChanged)
    /// Why nothing can be shown: `missing`, `forbidden` or `slow`.
    Q_PROPERTY(QString problem READ problem NOTIFY loadingChanged)
    Q_PROPERTY(bool writable READ writable NOTIFY listed)
    /// In bytes, -1 if unknown.
    Q_PROPERTY(qreal free READ free NOTIFY listed)
    Q_PROPERTY(bool hidden READ hidden WRITE setHidden NOTIFY orderChanged)
    /// `name`, `time` or `size`.
    Q_PROPERTY(QString order READ order WRITE setOrder NOTIFY orderChanged)
    Q_PROPERTY(int chosen READ chosen NOTIFY chosenChanged)
    Q_PROPERTY(qreal chosenSize READ chosenSize NOTIFY chosenChanged)

public:
    enum Role { Name = Qt::UserRole + 1, Path, IsFolder, Size, Time, Kind, Chosen, Origin };

    struct Entry
    {
        QString name;
        QString path;
        bool folder = false;
        qint64 size = 0;
        QDateTime time;
        QString kind;
        QString origin;
    };
    struct Listing
    {
        QList<Entry> entries;
        QString problem;
        bool writable = false;
        bool remote = false;
        qint64 free = -1;
    };

    explicit Folder(QObject *parent = nullptr);
    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    QString path() const { return m_path; }
    void setPath(const QString &path);
    bool isTrash() const;
    int count() const { return int(m_entries.size()); }
    bool loading() const { return m_loading; }
    QString problem() const { return m_problem; }
    bool writable() const { return m_writable; }
    qreal free() const { return qreal(m_free); }
    bool hidden() const { return m_hidden; }
    void setHidden(bool hidden);
    QString order() const { return m_order; }
    void setOrder(const QString &order);
    int chosen() const { return int(m_chosen.size()); }
    qreal chosenSize() const;

    Q_INVOKABLE void refresh();
    Q_INVOKABLE void toggle(int row);
    Q_INVOKABLE void chooseAll();
    Q_INVOKABLE void chooseNone();
    /// What is chosen, in the order it is shown.
    Q_INVOKABLE QStringList chosenPaths() const;
    /// Roles by their names, empty for a row that is not there.
    Q_INVOKABLE QVariantMap at(int row) const;
    Q_INVOKABLE int find(const QString &name) const;

    /// `folder`, `image`, `video` and so on, by the ending.
    static QString kindOf(const QFileInfo &info);
    static Listing list(const QString &path, bool hidden);
    static void sort(QList<Entry> &entries, const QString &order);

Q_SIGNALS:
    void pathChanged();
    void listed();
    void loadingChanged();
    void orderChanged();
    void chosenChanged();

private:
    void show(const Listing &listing);

    QString m_path;
    QList<Entry> m_entries;
    QSet<QString> m_chosen;
    QString m_order = QStringLiteral("name");
    QString m_problem;
    bool m_hidden = false;
    bool m_loading = false;
    bool m_writable = false;
    qint64 m_free = -1;
    /// Answers for a directory the user has left are not shown.
    int m_question = 0;
    /// What the open question is about, and whether to ask it once more.
    QString m_asked;
    bool m_again = false;
    QFileSystemWatcher m_watcher;
    QTimer m_soon;
    QTimer m_patience;
    QTimer m_regular;
};
