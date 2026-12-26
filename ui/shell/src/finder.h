// Finds files by their names and solves small sums, for the search over
// everything.
#pragma once

#include <QElapsedTimer>
#include <QObject>
#include <QStringList>
#include <QThreadPool>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>
#include <optional>

class QJSEngine;
class QQmlEngine;

class Finder : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// What `look` has found: maps with `path`, `name`, `folder` and `place`.
    Q_PROPERTY(QVariantList files READ files NOTIFY filesChanged)
    /// The same for what was used last, by any program. See `recall`.
    Q_PROPERTY(QVariantList recent READ recent NOTIFY recentChanged)

public:
    static Finder *create(QQmlEngine *, QJSEngine *);
    ~Finder() override;
    QVariantList files() const { return m_files; }
    QVariantList recent() const { return m_recent; }
    /// Files in the home directory whose name contains all these words.
    Q_INVOKABLE void look(const QString &words);
    /// Reads the list programs share. `own` are the files Pi-Deck has opened,
    /// each with the second it did in front of it.
    Q_INVOKABLE void recall(const QStringList &own);
    /// The result of `3 * (4 + 0,5)`, or empty if it is no sum.
    Q_INVOKABLE static QString calculate(const QString &text);

    /// Paths and the second they were last used, from `recently-used.xbel`.
    static QList<std::pair<qint64, QString>> readRecent(const QByteArray &list);
    /// All files worth finding, without hidden folders and build results.
    static QStringList index(const QString &root, int most);
    /// The best ones first: name begins with it, a word does, or contains it.
    static QStringList match(const QStringList &paths, const QString &words, int most);
    static std::optional<double> solve(const QString &text);

Q_SIGNALS:
    void filesChanged();
    void recentChanged();

private:
    explicit Finder(QObject *parent);
    QThreadPool m_worker;
    /// Only touched by the worker.
    QStringList m_index;
    QElapsedTimer m_age;
    QVariantList m_files;
    QVariantList m_recent;
    int m_question = 0;
};
