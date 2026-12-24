// Copies, moves and deletes files. No user interface here, everything blocks
// and belongs into a thread of its own.
#pragma once

#include <QHash>
#include <QSet>
#include <QString>
#include <QStringList>
#include <functional>

namespace fileops {

/// Called with the bytes that were worked through since the last time. What is
/// copied counts twice, because it is read again and compared. Returns `false`
/// to stop.
using Report = std::function<bool(qint64)>;

/// What to do if something with this name is already there.
enum class Clash { Skip, Replace, Both };

struct Outcome
{
    /// Empty if everything went well.
    QString error = {};
    /// The file it was about.
    QString file = {};
    bool stopped = false;
    /// Links and devices a file system cannot keep, or what was already there.
    int skipped = 0;
    /// The number behind `error`, 0 if there is none.
    int code = 0;

    bool ok() const { return error.isEmpty() && !stopped; }
};

struct Amount
{
    qint64 bytes = 0;
    int files = 0;
};

/// What another attempt has to know about the one before.
struct Attempt
{
    /// Where something goes that has been begun or got another name.
    QHash<QString, QString> targets = {};
    /// Files that have arrived, and whatever was moved as a whole.
    QSet<QString> done = {};
};

Amount measure(const QStringList &paths, const std::function<bool()> &stop = {});

/// Copies files and directories into a directory. Everything goes to a file
/// next to the target first, which is compared with the source and then gets
/// its name. If that breaks off, the next attempt goes on from there.
Outcome copy(const QStringList &paths, const QString &directory, Clash clash, const Report &report, Attempt *attempt = nullptr);

/// Renames where possible. Otherwise the source only goes once the copy was
/// compared.
Outcome move(const QStringList &paths, const QString &directory, Clash clash, const Report &report, Attempt *attempt = nullptr);

/// Into the trash of this disk, on a NAS into `.papierkorb` of the share.
Outcome trash(const QStringList &paths);

/// For good.
Outcome remove(const QStringList &paths, const std::function<bool()> &stop = {});

/// Puts things from the trash back where they were.
Outcome restore(const QStringList &trashed);

/// Which of these names are already in the directory.
QStringList clashes(const QStringList &paths, const QString &directory);

/// `name (2).txt`, or the name itself if nothing is there.
QString freeName(const QString &directory, const QString &name);

/// This number means that another computer does not answer any more.
bool isAway(int code);

/// The disk belongs to another computer.
bool isRemote(const QString &path);

/// Files of a transfer that has not finished are not shown.
bool isPart(const QString &name);

/// Where the trash of this user is.
QString trashDirectory();
/// Where something in the trash came from, empty if nobody knows.
QString originOf(const QString &trashed);

} // namespace fileops
