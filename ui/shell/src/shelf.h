// The programs Debian describes, and how to read what others say about
// programs. No network here.
#pragma once

#include <QHash>
#include <QObject>
#include <QSet>
#include <QStringList>
#include <QVariantList>
#include <memory>

namespace AppStream
{
class Component;
class Pool;
}

/// A program is a map with `id`, `name`, `about`, `icon`, `by` and `sources`.
/// A source is a map with `pick`, which is `apt:package` or `flatpak:id` as the
/// system service understands it, and what is known: `version`, `download`,
/// `disk`, `verified`.
namespace shelf {

/// The programs of an answer of Flathub that run on this processor.
QVariantList readHits(const QByteArray &answer, const QString &architecture);
/// Everything about one program: `text`, `pictures`, `home`, `licence`, `free`
/// and the rest of the map. Empty if there is no such program.
QVariantMap readSheet(const QByteArray &answer);
/// Adds `download` and `disk`. Empty if it does not run on this processor.
QVariantMap readSize(const QByteArray &answer, const QString &architecture);
/// `aarch64` for `arm64`.
QString architecture();

/// Keeps paragraphs and lists of a description and nothing else, it may come
/// from anybody.
QString plain(const QString &markup);
/// One list out of two. What both have is one program with two sources, and
/// what is called like the words comes first.
QVariantList merge(const QVariantList &debian, const QVariantList &flathub, const QString &words);
/// Adds what is new in `more` without moving anything.
QVariantList append(const QVariantList &shown, const QVariantList &more);
/// The same program under two names, such as `org.kde.krita.desktop`.
QString key(const QString &id);

/// Names and summaries from `apt-cache search`, without libraries and other
/// parts of programs, the most fitting first.
QVariantList readPackages(const QString &answer, const QString &words, const QSet<QString> &known, int most);
/// `version`, `download`, `disk`, `text` and `home` from `apt-cache show`.
QVariantMap readPackage(const QString &answer);
/// Picks of everything that is installed, from the list of dpkg.
QSet<QString> readInstalled(const QByteArray &status);

} // namespace shelf

/// Reads the descriptions of Debian. Lives in a thread of its own, because the
/// first time takes seconds.
class Shelf : public QObject
{
    Q_OBJECT

public:
    explicit Shelf(QObject *parent = nullptr);
    ~Shelf() override;

    /// For tests: only descriptions from this directory.
    void useOnly(const QString &directory, const QString &cache);
    /// Reads everything again if it has changed.
    void open(const QString &language);
    void search(int round, const QString &words);
    void browse(int round, const QStringList &categories);
    /// `pick` or `id` has to be known.
    void describe(int round, const QString &pick, const QString &id);
    /// Reads what is installed.
    void take();
    /// Finds the entries in the menu a program has brought.
    void findStarts(int round, const QString &pick);

Q_SIGNALS:
    /// `icons` by pick.
    void opened(int count, const QHash<QString, QString> &icons);
    void found(int round, const QVariantList &programs, const QSet<QString> &packages);
    void browsed(int round, const QVariantList &programs);
    void described(int round, const QVariantMap &sheet);
    void taken(const QSet<QString> &installed);
    void startsFound(int round, const QStringList &ids);

private:
    struct Entry
    {
        QVariantMap program;
        QStringList categories;
        QString package;
    };
    QVariantMap read(const AppStream::Component &component) const;

    std::unique_ptr<AppStream::Pool> m_pool;
    QList<Entry> m_entries;
    QHash<QString, qsizetype> m_byId;
    QHash<QString, qsizetype> m_byPackage;
    QString m_only;
    QString m_cache;
    QString m_stamp;
};
