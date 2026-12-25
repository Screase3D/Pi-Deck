#include "shelf.h"

#include <AppStreamQt/component-box.h>
#include <AppStreamQt/component.h>
#include <AppStreamQt/developer.h>
#include <AppStreamQt/icon.h>
#include <AppStreamQt/image.h>
#include <AppStreamQt/pool.h>
#include <AppStreamQt/screenshot.h>
#include <QCollator>
#include <QDateTime>
#include <QDir>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QRegularExpression>
#include <QSysInfo>
#include <algorithm>

using namespace Qt::StringLiterals;

namespace {

/// Longer descriptions nobody reads on seven inches.
constexpr qsizetype longest = 6000;
constexpr int mostPictures = 8;

QVariantMap source(const QString &pick)
{
    return {{u"pick"_s, pick}};
}

/// Only the web, and only encrypted.
QString webAddress(const QString &text)
{
    const QUrl url(text, QUrl::StrictMode);
    return url.isValid() && url.scheme() == "https"_L1 ? url.toString() : QString();
}

int number(const QJsonValue &value)
{
    // Flathub writes the size of pictures as text.
    return value.isString() ? value.toString().toInt() : value.toInt();
}

/// How well a name fits to the words, less is better.
int distance(const QString &name, const QString &words)
{
    const auto low = name.toLower();
    if (low == words) {
        return 0;
    }
    if (low.startsWith(words)) {
        return 1;
    }
    return low.contains(words) ? 2 : 3;
}

QString packageOf(const QVariantMap &program)
{
    const auto sources = program.value(u"sources"_s).toList();
    for (const auto &one : sources) {
        const auto pick = one.toMap().value(u"pick"_s).toString();
        if (pick.startsWith("apt:"_L1)) {
            return pick.mid(4);
        }
    }
    return {};
}

/// `org.gimp.GIMP` and the package `gimp` of a program called GIMP.
bool sameProgram(const QVariantMap &debian, const QVariantMap &flathub)
{
    const auto id = flathub.value(u"id"_s).toString();
    if (shelf::key(debian.value(u"id"_s).toString()) == shelf::key(id)) {
        return true;
    }
    const auto last = id.section(u'.', -1).toLower();
    return last == packageOf(debian)
        && debian.value(u"name"_s).toString().compare(flathub.value(u"name"_s).toString(), Qt::CaseInsensitive) == 0;
}

} // namespace

QString shelf::architecture()
{
    const auto name = QSysInfo::buildCpuArchitecture();
    return name == "arm64"_L1 ? u"aarch64"_s : name;
}

QString shelf::key(const QString &id)
{
    auto key = id.toLower();
    if (key.endsWith(".desktop"_L1)) {
        key.chop(8);
    }
    return key;
}

QString shelf::plain(const QString &markup)
{
    static const QRegularExpression tag(u"<(/?)([a-zA-Z0-9]+)(?:\\s[^<>]*)?/?>|<!--.*?-->"_s, QRegularExpression::DotMatchesEverythingOption);
    static const QHash<QString, QString> kept{{u"p"_s, u"p"_s}, {u"ul"_s, u"ul"_s}, {u"ol"_s, u"ol"_s}, {u"li"_s, u"li"_s}, {u"em"_s, u"i"_s}, {u"i"_s, u"i"_s},
                                              {u"b"_s, u"b"_s}, {u"strong"_s, u"b"_s}, {u"code"_s, u"i"_s}, {u"br"_s, u"br"_s}};
    static const QRegularExpression spaces(u"\\s+"_s);
    QString text;
    qsizetype at = 0;
    auto tags = tag.globalMatch(markup);
    const auto take = [&](qsizetype end) {
        auto part = markup.mid(at, end - at);
        part.replace(spaces, u" "_s);
        // A bracket that belongs to no tag is only a bracket.
        text += part.replace(u'<', "&lt;"_L1);
    };
    while (tags.hasNext()) {
        const auto one = tags.next();
        take(one.capturedStart());
        at = one.capturedEnd();
        if (const auto name = kept.value(one.captured(2).toLower()); !name.isEmpty()) {
            text += u'<' + one.captured(1) + name + u'>';
        }
        if (text.size() > longest && one.captured(1) == "/"_L1 && one.captured(2).toLower() == "p"_L1) {
            return text.trimmed();
        }
    }
    take(markup.size());
    return text.trimmed();
}

QVariantList shelf::readHits(const QByteArray &answer, const QString &architecture)
{
    QVariantList programs;
    const auto hits = QJsonDocument::fromJson(answer).object()["hits"_L1].toArray();
    for (const auto &one : hits) {
        const auto hit = one.toObject();
        const auto id = hit["app_id"_L1].toString();
        const auto name = hit["name"_L1].toString();
        const auto type = hit["type"_L1].toString();
        if (id.isEmpty() || name.isEmpty() || !hit["arches"_L1].toArray().contains(architecture)
            || !(type.isEmpty() || type.startsWith("desktop"_L1) || type == "console-application"_L1)) {
            continue;
        }
        auto origin = source(u"flatpak:"_s + id);
        origin.insert(u"verified"_s, hit["verification_verified"_L1].toBool());
        programs << QVariantMap{{u"id"_s, id},
                                {u"name"_s, name},
                                {u"about"_s, hit["summary"_L1].toString()},
                                {u"icon"_s, webAddress(hit["icon"_L1].toString())},
                                {u"by"_s, hit["developer_name"_L1].toString()},
                                {u"installs"_s, hit["installs_last_month"_L1].toInt()},
                                {u"sources"_s, QVariantList{origin}}};
    }
    return programs;
}

QVariantMap shelf::readSheet(const QByteArray &answer)
{
    const auto root = QJsonDocument::fromJson(answer).object();
    const auto id = root["id"_L1].toString();
    if (id.isEmpty() || root["name"_L1].toString().isEmpty()) {
        return {};
    }
    QVariantList pictures;
    const auto screenshots = root["screenshots"_L1].toArray();
    for (const auto &one : screenshots) {
        QString small;
        QString large;
        int smallWidth = 0;
        int largeWidth = 0;
        const auto sizes = one.toObject()["sizes"_L1].toArray();
        for (const auto &size : sizes) {
            const auto file = size.toObject();
            const auto address = webAddress(file["src"_L1].toString());
            const int width = number(file["width"_L1]);
            if (address.isEmpty() || width <= 0) {
                continue;
            }
            // The strip is about 340 wide, twice as fine is enough.
            if (small.isEmpty() || (width >= 600 ? smallWidth < 600 || width < smallWidth : width > smallWidth && smallWidth < 600)) {
                small = address;
                smallWidth = width;
            }
            // The original may have any size.
            if (large.isEmpty() || (width <= 1300 ? largeWidth > 1300 || width > largeWidth : width < largeWidth)) {
                large = address;
                largeWidth = width;
            }
        }
        if (!small.isEmpty()) {
            pictures << QVariantMap{{u"small"_s, small}, {u"large"_s, large}, {u"text"_s, one.toObject()["caption"_L1].toString()}};
        }
        if (pictures.size() == mostPictures) {
            break;
        }
    }
    const auto metadata = root["metadata"_L1].toObject();
    const auto releases = root["releases"_L1].toArray();
    auto origin = source(u"flatpak:"_s + id);
    origin.insert(u"verified"_s, metadata["flathub::verification::verified"_L1].toVariant().toString() == "true"_L1);
    if (!releases.isEmpty()) {
        origin.insert(u"version"_s, releases.first().toObject()["version"_L1].toString());
    }
    return {{u"id"_s, id},
            {u"name"_s, root["name"_L1].toString()},
            {u"about"_s, root["summary"_L1].toString()},
            {u"text"_s, plain(root["description"_L1].toString())},
            {u"icon"_s, webAddress(root["icon"_L1].toString())},
            {u"by"_s, root["developer_name"_L1].toString()},
            {u"home"_s, webAddress(root["urls"_L1].toObject()["homepage"_L1].toString())},
            {u"licence"_s, root["project_license"_L1].toString()},
            {u"free"_s, root["is_free_license"_L1].toBool()},
            {u"old"_s, root["is_eol"_L1].toBool()},
            {u"pictures"_s, pictures},
            {u"sources"_s, QVariantList{origin}}};
}

QVariantMap shelf::readSize(const QByteArray &answer, const QString &architecture)
{
    const auto root = QJsonDocument::fromJson(answer).object();
    if (!root["arches"_L1].toArray().contains(architecture)) {
        return {};
    }
    return {{u"download"_s, root["download_size"_L1].toDouble()}, {u"disk"_s, root["installed_size"_L1].toDouble()}};
}

QVariantList shelf::merge(const QVariantList &debian, const QVariantList &flathub, const QString &words)
{
    QVariantList all;
    QList<bool> used(debian.size(), false);
    for (const auto &one : flathub) {
        auto program = one.toMap();
        for (qsizetype i = 0; i < debian.size(); ++i) {
            const auto own = debian.at(i).toMap();
            if (!used.at(i) && sameProgram(own, program)) {
                used[i] = true;
                // Debian first, it is smaller and updated with the system.
                program.insert(u"sources"_s, own.value(u"sources"_s).toList() + program.value(u"sources"_s).toList());
                break;
            }
        }
        all << program;
    }
    for (qsizetype i = 0; i < debian.size(); ++i) {
        if (!used.at(i)) {
            all << debian.at(i);
        }
    }
    const auto low = words.toLower();
    std::stable_sort(all.begin(), all.end(), [&low](const QVariant &a, const QVariant &b) {
        return distance(a.toMap().value(u"name"_s).toString(), low) < distance(b.toMap().value(u"name"_s).toString(), low);
    });
    return all;
}

QVariantList shelf::append(const QVariantList &shown, const QVariantList &more)
{
    auto all = shown;
    for (const auto &one : more) {
        const auto program = one.toMap();
        const auto at = std::find_if(all.begin(), all.end(), [&program](const QVariant &other) {
            const auto own = other.toMap();
            return !packageOf(own).isEmpty() ? sameProgram(own, program) : key(own.value(u"id"_s).toString()) == key(program.value(u"id"_s).toString());
        });
        if (at == all.end()) {
            all << program;
            continue;
        }
        auto own = at->toMap();
        auto sources = own.value(u"sources"_s).toList();
        const auto others = program.value(u"sources"_s).toList();
        for (const auto &other : others) {
            const auto pick = other.toMap().value(u"pick"_s);
            if (std::none_of(sources.cbegin(), sources.cend(), [&pick](const QVariant &s) { return s.toMap().value(u"pick"_s) == pick; })) {
                sources << other;
            }
        }
        own.insert(u"sources"_s, sources);
        *at = own;
    }
    return all;
}

QVariantList shelf::readPackages(const QString &answer, const QString &words, const QSet<QString> &known, int most)
{
    // Parts of programs come along by themselves.
    static const QRegularExpression part(
        u"^(lib|gir1|python3?-|ruby-|golang-|node-|php|r-cran|r-bioc|elpa-|fonts-|language-|hunspell-|hyphen-|mythes-|task-|linux-(image|headers|modules)|qml6?-|qt[56]|gcc-|cpp-|g\\+\\+-)|-(dev|dbg|dbgsym|doc|docs|data|common|perl|examples|l10n|locales?|plugins?|tests?|udeb)$"_s);
    struct Found
    {
        QString name;
        QString about;
    };
    QList<Found> all;
    const auto lines = QStringView(answer).split(u'\n');
    for (const auto line : lines) {
        const auto end = line.indexOf(u" - ");
        if (end <= 0) {
            continue;
        }
        const auto name = line.left(end).toString();
        if (!known.contains(name) && !part.match(name).hasMatch()) {
            all << Found{name, line.mid(end + 3).trimmed().toString()};
        }
    }
    const auto low = words.toLower();
    std::stable_sort(all.begin(), all.end(), [&low](const Found &a, const Found &b) {
        const int first = distance(a.name, low);
        const int second = distance(b.name, low);
        return first != second ? first < second : a.name.size() < b.name.size();
    });
    QVariantList programs;
    for (const auto &one : all.mid(0, most)) {
        programs << QVariantMap{{u"id"_s, one.name}, {u"name"_s, one.name}, {u"about"_s, one.about}, {u"package"_s, true}, {u"sources"_s, QVariantList{source(u"apt:"_s + one.name)}}};
    }
    return programs;
}

QVariantMap shelf::readPackage(const QString &answer)
{
    QVariantMap sheet;
    QString text;
    bool inText = false;
    const auto lines = QStringView(answer).split(u'\n');
    for (const auto line : lines) {
        if (line.isEmpty() && !sheet.isEmpty()) {
            break;
        }
        if (inText && line.startsWith(u' ')) {
            const auto words = line.trimmed();
            // A point stands for an empty line, two spaces for a line of its own.
            if (words == u'.') {
                text += "</p><p>"_L1;
            } else {
                text += (line.startsWith(u"  ") || words.startsWith(u'*') || words.startsWith(u'-') ? u"<br>"_s : u" "_s) + words.toString().toHtmlEscaped();
            }
            continue;
        }
        inText = false;
        const auto end = line.indexOf(u':');
        const auto name = line.left(std::max<qsizetype>(end, 0));
        const auto value = line.mid(end + 1).trimmed().toString();
        if (name == "Version"_L1) {
            // Neither the epoch nor what Debian counts matter to anybody.
            static const QRegularExpression own(u"^[0-9]+:|[+~](dfsg|ds|repack).*$|-[^-]*$"_s);
            sheet.insert(u"version"_s, QString(value).remove(own));
        } else if (name == "Size"_L1) {
            sheet.insert(u"download"_s, value.toDouble());
        } else if (name == "Installed-Size"_L1) {
            sheet.insert(u"disk"_s, value.toDouble() * 1024);
        } else if (name == "Homepage"_L1) {
            sheet.insert(u"home"_s, webAddress(value));
        } else if (name.startsWith("Description"_L1) && name != "Description-md5"_L1) {
            sheet.insert(u"about"_s, value);
            text.clear();
            inText = true;
        }
    }
    if (!text.trimmed().isEmpty()) {
        sheet.insert(u"text"_s, u"<p>"_s + text.trimmed() + u"</p>"_s);
    }
    return sheet;
}

QSet<QString> shelf::readInstalled(const QByteArray &status)
{
    QSet<QString> picks;
    QByteArrayView name;
    qsizetype at = 0;
    while (at < status.size()) {
        auto end = status.indexOf('\n', at);
        if (end < 0) {
            end = status.size();
        }
        const auto line = QByteArrayView(status).sliced(at, end - at);
        at = end + 1;
        if (line.startsWith("Package: ")) {
            name = line.sliced(9);
        } else if (line == "Status: install ok installed" && !name.isEmpty()) {
            picks.insert(u"apt:"_s + QString::fromLatin1(name));
        }
    }
    return picks;
}

// ------------------------------------------------------------------- Debian

Shelf::Shelf(QObject *parent)
    : QObject(parent)
{
}

Shelf::~Shelf() = default;

void Shelf::useOnly(const QString &directory, const QString &cache)
{
    m_only = directory;
    m_cache = cache;
}

QVariantMap Shelf::read(const AppStream::Component &component) const
{
    QString icon;
    uint size = 0;
    const auto icons = component.icons();
    for (const auto &one : icons) {
        const auto url = one.url();
        // Larger than needed is only slower.
        const auto better = size == 0 || (size < 64 ? one.width() > size : one.width() >= 64 && one.width() < size);
        if (one.kind() == AppStream::Icon::KindStock || url.isEmpty() || !better) {
            continue;
        }
        if (url.isLocalFile() ? QFileInfo::exists(url.toLocalFile()) : url.scheme() == "https"_L1) {
            icon = url.toString();
            size = one.width();
        }
    }
    return {{u"id"_s, component.id()},
            {u"name"_s, component.name()},
            {u"about"_s, component.summary()},
            {u"icon"_s, icon},
            {u"by"_s, component.developer().name()},
            {u"sources"_s, QVariantList{source(u"apt:"_s + component.packageNames().value(0))}}};
}

void Shelf::open(const QString &language)
{
    // What apt has fetched. Its hook puts links to it there.
    const QFileInfo lists(m_only.isEmpty() ? u"/var/lib/swcatalog/yaml"_s : m_only);
    const auto stamp = lists.lastModified().toString(Qt::ISODateWithMs) + language;
    if (m_pool && stamp == m_stamp) {
        Q_EMIT opened(int(m_entries.size()), {});
        return;
    }
    m_stamp = stamp;
    m_entries.clear();
    m_byId.clear();
    m_byPackage.clear();
    m_pool = std::make_unique<AppStream::Pool>();
    // Only what can be installed, not what other programs have brought.
    m_pool->setFlags(AppStream::Pool::FlagLoadOsCatalog);
    m_pool->setLocale(language);
    if (!m_only.isEmpty()) {
        m_pool->setLoadStdDataLocations(false);
        m_pool->overrideCacheLocations(m_cache, m_cache);
        m_pool->addExtraDataLocation(m_only, AppStream::Metadata::FormatStyleCatalog);
    }
    if (!m_pool->load()) {
        qWarning("the descriptions of programs: %s", qPrintable(m_pool->lastError()));
    }
    QSet<QString> seen;
    QHash<QString, QString> icons;
    for (const auto kind : {AppStream::Component::KindDesktopApp, AppStream::Component::KindConsoleApp}) {
        const auto components = m_pool->componentsByKind(kind).toList();
        for (const auto &component : components) {
            const auto package = component.packageNames().value(0);
            if (package.isEmpty() || component.name().isEmpty()) {
                continue;
            }
            // Backports and updates have the same programs once more.
            const auto id = shelf::key(component.id());
            if (seen.contains(id)) {
                continue;
            }
            seen.insert(id);
            m_byId.insert(id, m_entries.size());
            if (!m_byPackage.contains(package)) {
                m_byPackage.insert(package, m_entries.size());
            }
            m_entries << Entry{read(component), component.categories(), package};
            icons.insert(u"apt:"_s + package, m_entries.last().program.value(u"icon"_s).toString());
        }
    }
    Q_EMIT opened(int(m_entries.size()), icons);
}

void Shelf::search(int round, const QString &words)
{
    QVariantList programs;
    QSet<QString> packages;
    if (m_pool) {
        const auto components = m_pool->search(words).toList();
        for (const auto &component : components) {
            const auto at = m_byId.value(shelf::key(component.id()), -1);
            if (at >= 0 && !packages.contains(m_entries.at(at).package)) {
                packages.insert(m_entries.at(at).package);
                programs << m_entries.at(at).program;
            }
        }
    }
    Q_EMIT found(round, programs, packages);
}

void Shelf::browse(int round, const QStringList &categories)
{
    QVariantList programs;
    for (const auto &entry : std::as_const(m_entries)) {
        if (std::any_of(categories.cbegin(), categories.cend(), [&entry](const QString &c) { return entry.categories.contains(c); })) {
            programs << entry.program;
        }
    }
    QCollator order;
    order.setCaseSensitivity(Qt::CaseInsensitive);
    std::sort(programs.begin(), programs.end(), [&order](const QVariant &a, const QVariant &b) {
        return order.compare(a.toMap().value(u"name"_s).toString(), b.toMap().value(u"name"_s).toString()) < 0;
    });
    Q_EMIT browsed(round, programs);
}

void Shelf::describe(int round, const QString &pick, const QString &id)
{
    auto at = pick.startsWith("apt:"_L1) ? m_byPackage.value(pick.mid(4), -1) : -1;
    if (at < 0 && !id.isEmpty()) {
        at = m_byId.value(shelf::key(id), -1);
    }
    if (at < 0 || !m_pool) {
        Q_EMIT described(round, {});
        return;
    }
    auto sheet = m_entries.at(at).program;
    const auto components = m_pool->componentsById(sheet.value(u"id"_s).toString()).toList();
    if (components.isEmpty()) {
        Q_EMIT described(round, sheet);
        return;
    }
    const auto &component = components.first();
    QVariantList pictures;
    const auto screenshots = component.screenshotsAll();
    for (const auto &screenshot : screenshots) {
        if (screenshot.mediaKind() != AppStream::Screenshot::MediaKindImage || pictures.size() == mostPictures) {
            continue;
        }
        QString small;
        QString large;
        uint smallWidth = 0;
        uint largeWidth = 0;
        const auto images = screenshot.images();
        for (const auto &image : images) {
            const auto address = webAddress(image.url().toString());
            if (address.isEmpty()) {
                continue;
            }
            const auto width = image.width();
            if (small.isEmpty() || (width >= 600 ? smallWidth < 600 || width < smallWidth : width > smallWidth && smallWidth < 600)) {
                small = address;
                smallWidth = width;
            }
            if (large.isEmpty() || (width <= 1300 ? largeWidth > 1300 || width > largeWidth : width < largeWidth)) {
                large = address;
                largeWidth = width;
            }
        }
        if (!small.isEmpty()) {
            pictures << QVariantMap{{u"small"_s, small}, {u"large"_s, large}, {u"text"_s, screenshot.caption()}};
        }
    }
    sheet.insert(u"pictures"_s, pictures);
    sheet.insert(u"text"_s, shelf::plain(component.description()));
    sheet.insert(u"home"_s, webAddress(component.url(AppStream::Component::UrlKindHomepage).toString()));
    sheet.insert(u"licence"_s, component.projectLicense());
    sheet.insert(u"free"_s, component.isFloss());
    Q_EMIT described(round, sheet);
}

void Shelf::take()
{
    QFile file(u"/var/lib/dpkg/status"_s);
    QSet<QString> picks;
    if (file.open(QIODevice::ReadOnly)) {
        picks = shelf::readInstalled(file.readAll());
    }
    const auto flatpaks = QDir(u"/var/lib/flatpak/app"_s).entryList(QDir::Dirs | QDir::NoDotAndDotDot);
    for (const auto &id : flatpaks) {
        picks.insert(u"flatpak:"_s + id);
    }
    Q_EMIT taken(picks);
}

void Shelf::findStarts(int round, const QString &pick)
{
    QStringList ids;
    if (pick.startsWith("flatpak:"_L1)) {
        ids << pick.mid(8);
    } else if (pick.startsWith("apt:"_L1)) {
        const auto name = pick.mid(4);
        const auto lists = QDir(u"/var/lib/dpkg/info"_s).entryInfoList({name + u".list"_s, name + u":*.list"_s}, QDir::Files);
        for (const auto &list : lists) {
            QFile file(list.filePath());
            if (!file.open(QIODevice::ReadOnly)) {
                continue;
            }
            const auto lines = file.readAll().split('\n');
            for (const auto &line : lines) {
                if (line.startsWith("/usr/share/applications/") && line.endsWith(".desktop")) {
                    ids << QFileInfo(QString::fromUtf8(line)).completeBaseName();
                }
            }
        }
    }
    Q_EMIT startsFound(round, ids);
}
