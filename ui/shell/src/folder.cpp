#include "folder.h"

#include "fileops.h"
#include "session.h"

#include <QCollator>
#include <QCoreApplication>
#include <QDir>
#include <QFileInfo>
#include <QLocale>
#include <QPointer>
#include <QStorageInfo>
#include <QThreadPool>
#include <algorithm>

using namespace Qt::StringLiterals;

namespace {

/// Where the service puts folders of other computers, see `PLACE` in share.rs.
constexpr auto shares = "/media/pideck/"_L1;

const auto trashPath = u"trash:/"_s;

} // namespace

QString Folder::kindOf(const QFileInfo &info)
{
    if (info.isDir()) {
        return u"folder"_s;
    }
    static const QHash<QString, QString> kinds = [] {
        QHash<QString, QString> all;
        const auto put = [&all](const QString &kind, const char *endings) {
            for (const auto &ending : QString::fromLatin1(endings).split(u' ')) {
                all.insert(ending, kind);
            }
        };
        put(u"image"_s, "png jpg jpeg webp gif bmp svg tif tiff heic avif ico");
        put(u"music"_s, "mp3 flac ogg opus wav m4a aac wma");
        put(u"video"_s, "mp4 mkv webm avi mov m4v mpg mpeg ts wmv");
        put(u"archive"_s, "zip 7z rar tar gz xz zst bz2 tgz deb");
        put(u"code"_s, "c h cpp hpp rs py js ts qml sh json xml html css yaml yml toml ino go java lua cmake");
        put(u"text"_s, "txt md log ini conf cfg pdf doc docx odt csv");
        put(u"game"_s, "iso cso chd pbp gba gb gbc nds nes sfc smc z64 n64 v64 gen smd sms gg cue elf");
        return all;
    }();
    return kinds.value(info.suffix().toLower(), u"file"_s);
}

Folder::Folder(QObject *parent)
    : QAbstractListModel(parent)
{
    // Copying touches a directory many times.
    m_soon.setSingleShot(true);
    m_soon.setInterval(300);
    connect(&m_soon, &QTimer::timeout, this, &Folder::refresh);
    connect(&m_watcher, &QFileSystemWatcher::directoryChanged, &m_soon, qOverload<>(&QTimer::start));
    m_patience.setSingleShot(true);
    m_patience.setInterval(6000);
    connect(&m_patience, &QTimer::timeout, this, [this] {
        m_problem = u"slow"_s;
        Q_EMIT loadingChanged();
    });
    // Nobody tells about changes on another computer.
    m_regular.setInterval(20'000);
    connect(&m_regular, &QTimer::timeout, this, &Folder::refresh);
}

bool Folder::isTrash() const
{
    return m_path == trashPath;
}

int Folder::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : count();
}

QHash<int, QByteArray> Folder::roleNames() const
{
    return {{Name, "name"}, {Path, "path"},     {IsFolder, "folder"}, {Size, "size"},
            {Time, "time"}, {Kind, "kind"}, {Chosen, "chosen"},   {Origin, "origin"}};
}

QVariant Folder::data(const QModelIndex &index, int role) const
{
    if (!index.isValid() || index.row() >= m_entries.size()) {
        return {};
    }
    const auto &entry = m_entries.at(index.row());
    switch (role) {
    case Name:
        return entry.name;
    case Path:
        return entry.path;
    case IsFolder:
        return entry.folder;
    case Size:
        return qreal(entry.size);
    case Time:
        return entry.time;
    case Kind:
        return entry.kind;
    case Chosen:
        return m_chosen.contains(entry.path);
    case Origin:
        return entry.origin;
    default:
        return {};
    }
}

QVariantMap Folder::at(int row) const
{
    QVariantMap map;
    if (row >= 0 && row < m_entries.size()) {
        const auto names = roleNames();
        for (auto it = names.cbegin(); it != names.cend(); ++it) {
            map.insert(QString::fromLatin1(*it), data(index(row), it.key()));
        }
    }
    return map;
}

int Folder::find(const QString &name) const
{
    const auto it = std::ranges::find_if(m_entries, [&name](const Entry &e) { return e.name == name; });
    return it == m_entries.cend() ? -1 : int(it - m_entries.cbegin());
}

void Folder::setPath(const QString &path)
{
    const auto clean = path == trashPath || path.isEmpty() ? path : QDir::cleanPath(path);
    if (clean == m_path) {
        return;
    }
    if (const auto watched = m_watcher.directories(); !watched.isEmpty()) {
        m_watcher.removePaths(watched);
    }
    m_regular.stop();
    m_path = clean;
    m_chosen.clear();
    beginResetModel();
    m_entries.clear();
    endResetModel();
    Q_EMIT pathChanged();
    Q_EMIT chosenChanged();
    refresh();
}

void Folder::setHidden(bool hidden)
{
    if (hidden != m_hidden) {
        m_hidden = hidden;
        Q_EMIT orderChanged();
        refresh();
    }
}

void Folder::setOrder(const QString &order)
{
    if (order != m_order) {
        m_order = order;
        Q_EMIT orderChanged();
        beginResetModel();
        sort(m_entries, m_order);
        endResetModel();
        Q_EMIT listed();
    }
}

void Folder::refresh()
{
    if (m_path.isEmpty()) {
        return;
    }
    // The answer may take long, asking again would only hold on to one more
    // thread.
    const auto key = m_path + (m_hidden ? u'+' : u'-');
    if (m_loading && key == m_asked) {
        m_again = true;
        return;
    }
    m_asked = key;
    m_again = false;
    const int question = ++m_question;
    m_loading = true;
    m_patience.start();
    Q_EMIT loadingChanged();
    // A NAS that has gone may hold on to this thread for a while. It must not
    // take them from everything else.
    static QThreadPool near;
    static QThreadPool far;
    near.setMaxThreadCount(4);
    far.setMaxThreadCount(4);
    const QPointer<Folder> self(this);
    (m_path.startsWith(shares) ? far : near).start([self, question, path = m_path, hidden = m_hidden, order = m_order] {
        auto listing = list(path, hidden);
        sort(listing.entries, order);
        // This list may be gone by then, the program itself is not.
        QMetaObject::invokeMethod(QCoreApplication::instance(), [self, question, order, listing]() mutable {
            if (self && question == self->m_question) {
                if (order != self->m_order) {
                    sort(listing.entries, self->m_order);
                }
                self->show(listing);
                if (self->m_again) {
                    self->refresh();
                }
            }
        });
    });
}

void Folder::show(const Listing &listing)
{
    m_patience.stop();
    m_loading = false;
    m_problem = listing.problem;
    m_writable = listing.writable;
    m_free = listing.free;
    const auto same = [](const Entry &a, const Entry &b) {
        return a.path == b.path && a.size == b.size && a.time == b.time;
    };
    if (!std::ranges::equal(m_entries, listing.entries, same)) {
        QSet<QString> there;
        for (const auto &entry : listing.entries) {
            there << entry.path;
        }
        m_chosen.intersect(there);
        // The rows before and after a change stay, so that nothing jumps.
        qsizetype front = 0;
        const auto &fresh = listing.entries;
        while (front < m_entries.size() && front < fresh.size() && same(m_entries[front], fresh[front])) {
            ++front;
        }
        qsizetype back = 0;
        while (back < m_entries.size() - front && back < fresh.size() - front
               && same(m_entries[m_entries.size() - 1 - back], fresh[fresh.size() - 1 - back])) {
            ++back;
        }
        if (const auto gone = m_entries.size() - front - back; gone > 0) {
            beginRemoveRows({}, int(front), int(front + gone - 1));
            m_entries.remove(front, gone);
            endRemoveRows();
        }
        if (const auto added = fresh.size() - front - back; added > 0) {
            beginInsertRows({}, int(front), int(front + added - 1));
            m_entries = fresh;
            endInsertRows();
        }
        Q_EMIT chosenChanged();
    }
    if (listing.problem == "slow"_L1) {
        // Comes back by itself.
        m_regular.start();
    } else if (listing.problem.isEmpty()) {
        if (listing.remote) {
            m_regular.start();
        } else if (m_watcher.directories().isEmpty()) {
            m_watcher.addPath(isTrash() ? fileops::trashDirectory() + u"/files"_s : m_path);
        }
    }
    Q_EMIT loadingChanged();
    Q_EMIT listed();
}

Folder::Listing Folder::list(const QString &path, bool hidden)
{
    Listing listing;
    const bool trash = path == trashPath;
    const QString directory = trash ? fileops::trashDirectory() + u"/files"_s : path;
    const QFileInfo info(directory);
    if (!info.isDir()) {
        // An empty trash may not even exist.
        listing.problem = trash ? QString() : u"missing"_s;
        // It is not gone if the whole NAS is.
        if (const auto share = path.section(u'/', 0, 3); path.startsWith(shares) && !QFileInfo(share).isDir()) {
            listing.problem = u"slow"_s;
        }
        return listing;
    }
    if (!info.isReadable() || !info.isExecutable()) {
        listing.problem = u"forbidden"_s;
        return listing;
    }
    listing.writable = info.isWritable();
    listing.remote = fileops::isRemote(directory);
    listing.free = QStorageInfo(directory).bytesAvailable();
    auto filter = QDir::AllEntries | QDir::System | QDir::NoDotAndDotDot;
    if (hidden || trash) {
        filter |= QDir::Hidden;
    }
    const auto entries = QDir(directory).entryInfoList(filter, QDir::NoSort);
    for (const auto &one : entries) {
        if (fileops::isPart(one.fileName())) {
            continue;
        }
        Entry entry{.name = one.fileName(),
                    .path = one.filePath(),
                    .folder = one.isDir(),
                    .size = one.isDir() ? 0 : one.size(),
                    .time = one.lastModified(),
                    .kind = kindOf(one),
                    .origin = {}};
        if (trash) {
            entry.origin = fileops::originOf(one.filePath());
            if (!entry.origin.isEmpty()) {
                entry.name = QFileInfo(entry.origin).fileName();
            }
        }
        listing.entries << entry;
    }
    return listing;
}

void Folder::sort(QList<Entry> &entries, const QString &order)
{
    // Without a language nothing knows that 9 comes before 10.
    QCollator collator(QLocale().language() == QLocale::C ? QLocale(QLocale::English) : QLocale());
    collator.setNumericMode(true);
    collator.setCaseSensitivity(Qt::CaseInsensitive);
    std::ranges::sort(entries, [&](const Entry &a, const Entry &b) {
        if (a.folder != b.folder) {
            return a.folder;
        }
        if (order == "time"_L1 && a.time != b.time) {
            return a.time > b.time;
        }
        if (order == "size"_L1 && a.size != b.size) {
            return a.size > b.size;
        }
        const int by = collator.compare(a.name, b.name);
        return by != 0 ? by < 0 : a.path < b.path;
    });
}

qreal Folder::chosenSize() const
{
    qint64 sum = 0;
    for (const auto &entry : m_entries) {
        if (m_chosen.contains(entry.path)) {
            sum += entry.size;
        }
    }
    return qreal(sum);
}

void Folder::toggle(int row)
{
    if (row < 0 || row >= m_entries.size()) {
        return;
    }
    const auto &path = m_entries.at(row).path;
    if (!m_chosen.remove(path)) {
        m_chosen.insert(path);
    }
    Q_EMIT dataChanged(index(row), index(row), {Chosen});
    Q_EMIT chosenChanged();
}

void Folder::chooseAll()
{
    for (const auto &entry : std::as_const(m_entries)) {
        m_chosen.insert(entry.path);
    }
    if (!m_entries.isEmpty()) {
        Q_EMIT dataChanged(index(0), index(count() - 1), {Chosen});
    }
    Q_EMIT chosenChanged();
}

void Folder::chooseNone()
{
    m_chosen.clear();
    if (!m_entries.isEmpty()) {
        Q_EMIT dataChanged(index(0), index(count() - 1), {Chosen});
    }
    Q_EMIT chosenChanged();
}

QStringList Folder::chosenPaths() const
{
    QStringList paths;
    for (const auto &entry : m_entries) {
        if (m_chosen.contains(entry.path)) {
            paths << entry.path;
        }
    }
    return paths;
}
