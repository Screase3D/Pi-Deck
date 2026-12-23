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

public:
    static Finder *create(QQmlEngine *, QJSEngine *);
    ~Finder() override;
    QVariantList files() const { return m_files; }
    /// Files in the home directory whose name contains all these words.
    Q_INVOKABLE void look(const QString &words);
    /// The result of `3 * (4 + 0,5)`, or empty if it is no sum.
    Q_INVOKABLE static QString calculate(const QString &text);

    /// All files worth finding, without hidden folders and build results.
    static QStringList index(const QString &root, int most);
    /// The best ones first: name begins with it, a word does, or contains it.
    static QStringList match(const QStringList &paths, const QString &words, int most);
    static std::optional<double> solve(const QString &text);

Q_SIGNALS:
    void filesChanged();

private:
    explicit Finder(QObject *parent);
    QThreadPool m_worker;
    /// Only touched by the worker.
    QStringList m_index;
    QElapsedTimer m_age;
    QVariantList m_files;
    int m_question = 0;
};
