#include "store.h"

#include "daemon.h"
#include "session.h"
#include "shelf.h"

#include <QCoreApplication>
#include <QDateTime>
#include <QJSEngine>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocale>
#include <QNetworkReply>
#include <QProcess>
#include <QRegularExpression>
#include <algorithm>

using namespace Qt::StringLiterals;

namespace {

/// An hour, the lists of Flathub change about once a day.
constexpr qint64 fresh = 3600;
constexpr int perPage = 48;
constexpr int mostPackages = 24;

/// What an area is called at Flathub, and in the desktop files.
struct Area
{
    QStringList flathub;
    QStringList debian;
};

Area area(const QString &name)
{
    static const QHash<QString, Area> areas{
        {u"games"_s, {{u"game"_s}, {u"Game"_s}}},
        {u"web"_s, {{u"network"_s}, {u"Network"_s}}},
        {u"office"_s, {{u"office"_s, u"graphics"_s, u"education"_s, u"science"_s}, {u"Office"_s, u"Graphics"_s, u"Education"_s, u"Science"_s}}},
        {u"media"_s, {{u"audiovideo"_s}, {u"AudioVideo"_s, u"Audio"_s, u"Video"_s}}},
        {u"code"_s, {{u"development"_s}, {u"Development"_s}}},
        {u"tools"_s, {{u"utility"_s, u"system"_s}, {u"Utility"_s, u"System"_s}}},
    };
    return areas.value(name);
}

QVariantList byPopularity(QVariantList programs)
{
    std::stable_sort(programs.begin(), programs.end(), [](const QVariant &a, const QVariant &b) {
        return a.toMap().value(u"installs"_s).toInt() > b.toMap().value(u"installs"_s).toInt();
    });
    return programs;
}

bool flathubId(const QString &id)
{
    static const QRegularExpression form(u"^[A-Za-z0-9_][A-Za-z0-9_-]*(\\.[A-Za-z0-9_][A-Za-z0-9_-]*){2,}$"_s);
    return form.match(id).hasMatch() && id.size() < 256;
}

QVariantMap invented(const QString &id, const QString &name, const QString &de, const QString &en, const QString &by, const QStringList &picks)
{
    QVariantList sources;
    for (const auto &pick : picks) {
        sources << QVariantMap{{u"pick"_s, pick}, {u"verified"_s, pick.startsWith("flatpak"_L1)}};
    }
    return {{u"id"_s, id},
            {u"name"_s, name},
            {u"about"_s, QLocale().language() == QLocale::German ? de : en},
            {u"icon"_s, QString()},
            {u"by"_s, by},
            {u"sources"_s, sources}};
}

/// For the simulation.
QVariantList inventedPrograms()
{
    return {
        invented(u"org.example.Skizze"_s, u"Skizze"_s, u"Zeichnen mit Stift und Finger"_s, u"Draw with pen and finger"_s, u"Example Studio"_s, {u"apt:skizze"_s, u"flatpak:org.example.Skizze"_s}),
        invented(u"org.example.Funkturm"_s, u"Funkturm"_s, u"Radiosender aus aller Welt"_s, u"Radio stations from all over the world"_s, u"Wellen e. V."_s, {u"flatpak:org.example.Funkturm"_s}),
        invented(u"org.example.Kartenhaus"_s, u"Kartenhaus"_s, u"Zwölf Kartenspiele für zwischendurch"_s, u"Twelve card games for in between"_s, u"Asse und Buben"_s, {u"apt:kartenhaus"_s}),
        invented(u"org.example.Lupe"_s, u"Lupe"_s, u"Findet, was Platz braucht"_s, u"Finds what takes space"_s, u"Example Studio"_s, {u"apt:lupe"_s}),
        invented(u"org.example.Tintenfass"_s, u"Tintenfass"_s, u"Schreiben ohne Ablenkung"_s, u"Writing without distraction"_s, u"Feder & Co"_s, {u"flatpak:org.example.Tintenfass"_s}),
        invented(u"org.example.Sternwarte"_s, u"Sternwarte"_s, u"Der Himmel über dir, heute Nacht"_s, u"The sky above you, tonight"_s, u"Nachtwache"_s, {u"apt:sternwarte"_s, u"flatpak:org.example.Sternwarte"_s}),
        invented(u"org.example.Notenblatt"_s, u"Notenblatt"_s, u"Noten schreiben und abspielen"_s, u"Write music and play it"_s, u"Wellen e. V."_s, {u"flatpak:org.example.Notenblatt"_s}),
        invented(u"org.example.Bergwerk"_s, u"Bergwerk"_s, u"Graben, bauen, überleben"_s, u"Dig, build, survive"_s, u"Asse und Buben"_s, {u"flatpak:org.example.Bergwerk"_s}),
        invented(u"org.example.Postamt"_s, u"Postamt"_s, u"E-Mails auf einen Blick"_s, u"Mail at a glance"_s, u"Feder & Co"_s, {u"apt:postamt"_s}),
        invented(u"org.example.Dunkelkammer"_s, u"Dunkelkammer"_s, u"Fotos entwickeln wie früher"_s, u"Develop photos like in the old days"_s, u"Example Studio"_s, {u"apt:dunkelkammer"_s}),
    };
}

} // namespace

Store *Store::create(QQmlEngine *, QJSEngine *)
{
    static auto *store = new Store(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(store, QJSEngine::CppOwnership);
    return store;
}

Store::Store(QObject *parent)
    : QObject(parent)
    , m_server(u"https://flathub.org/api/v2"_s)
    , m_language(QLocale().name().section(u'_', 0, 0))
    , m_shelf(new Shelf)
{
    m_network.setRedirectPolicy(QNetworkRequest::NoLessSafeRedirectPolicy);
    m_shelf->moveToThread(&m_thread);
    connect(&m_thread, &QThread::finished, m_shelf, &QObject::deleteLater);
    connect(m_shelf, &Shelf::opened, this, [this](int count, const QHash<QString, QString> &icons) {
        m_icons.insert(icons);
        if (count == m_known) {
            return;
        }
        m_known = count;
        Q_EMIT knownChanged();
        // Whoever was faster than the descriptions sees them now.
        if (const auto debian = area(m_area).debian; !debian.isEmpty()) {
            QMetaObject::invokeMethod(m_shelf, [shelf = m_shelf, round = m_browsing, debian] { shelf->browse(round, debian); });
        }
        if (!m_words.isEmpty()) {
            searchNow();
        }
    });
    connect(m_shelf, &Shelf::browsed, this, [this](int round, const QVariantList &programs) {
        if (round == m_browsing) {
            putShelf(u"debian"_s, programs);
        }
    });
    connect(m_shelf, &Shelf::found, this, [this](int round, const QVariantList &programs, const QSet<QString> &packages) {
        if (round != m_searching) {
            return;
        }
        m_own = programs.mid(0, perPage);
        m_ownPackages = packages;
        m_ownThere = true;
        compose();
        findPackages();
    });
    connect(m_shelf, &Shelf::described, this, [this](int round, const QVariantMap &sheet) {
        if (round != m_opened) {
            return;
        }
        addToSheet(sheet);
        // Only now its real name is known.
        if (auto id = sheet.value(u"id"_s).toString(); !m_flathubAsked && !id.isEmpty()) {
            openFlathub(id);
        }
        const auto sources = sheet.value(u"sources"_s).toList();
        if (!sources.isEmpty() && !m_sheet.value(u"package"_s).toBool()) {
            readPackage(sources.first().toMap().value(u"pick"_s).toString().mid(4));
            return;
        }
        done();
    });
    connect(m_shelf, &Shelf::taken, this, [this](const QSet<QString> &installed) {
        if (installed == m_installed) {
            return;
        }
        m_installed = installed;
        ++m_stamp;
        Q_EMIT stampChanged();
    });
    connect(m_shelf, &Shelf::startsFound, this, [this](int round, const QStringList &ids) {
        if (round == m_opened && m_sheet.value(u"starts"_s).toStringList() != ids) {
            m_sheet.insert(u"starts"_s, ids);
            Q_EMIT sheetChanged();
        }
    });

    m_typing.setSingleShot(true);
    m_typing.setInterval(260);
    connect(&m_typing, &QTimer::timeout, this, &Store::searchNow);
    m_patience.setSingleShot(true);
    m_patience.setInterval(1100);
    connect(&m_patience, &QTimer::timeout, this, &Store::compose);
}

Store::~Store()
{
    if (m_process) {
        m_process->disconnect(this);
        m_process->kill();
        m_process->waitForFinished(500);
    }
    m_thread.quit();
    // Reading the descriptions for the first time cannot be stopped.
    if (m_thread.isRunning() && !m_thread.wait(2500)) {
        m_thread.terminate();
        m_thread.wait(500);
    }
}

void Store::begin()
{
    if (m_began) {
        return;
    }
    m_began = true;
    if (Session::isSimulated()) {
        m_known = 1200;
        Q_EMIT knownChanged();
        // The service pretends, so ask it instead of the system.
        const auto take = [this] {
            QSet<QString> picks;
            const auto programs = Daemon::instance()->programs();
            for (const auto &one : programs) {
                picks.insert(one.toMap().value(u"id"_s).toString());
            }
            m_installed = picks;
            ++m_stamp;
            Q_EMIT stampChanged();
        };
        connect(Daemon::instance(), &Daemon::programsChanged, this, take);
        take();
        return;
    }
    m_thread.start(QThread::LowPriority);
}

void Store::look()
{
    begin();
    refresh();
    if (!Session::isSimulated()) {
        QMetaObject::invokeMethod(m_shelf, [shelf = m_shelf, language = m_language] { shelf->open(language); });
    }
}

void Store::refresh()
{
    if (!m_began) {
        return;
    }
    if (Session::isSimulated()) {
        Daemon::instance()->loadPrograms();
        return;
    }
    QMetaObject::invokeMethod(m_shelf, [shelf = m_shelf, round = m_opened, sources = m_sheet.value(u"sources"_s).toList()] {
        shelf->take();
        if (!sources.isEmpty()) {
            shelf->findStarts(round, sources.first().toMap().value(u"pick"_s).toString());
        }
    });
}

bool Store::has(const QString &pick) const
{
    return m_installed.contains(pick);
}

QString Store::nameOf(const QString &pick) const
{
    const auto name = m_names.value(pick);
    if (!name.isEmpty()) {
        return name;
    }
    const auto rest = pick.section(u':', 1);
    return pick.startsWith("flatpak:"_L1) ? rest.section(u'.', -1) : rest.isEmpty() ? pick : rest;
}

void Store::remember(const QVariantList &programs)
{
    for (const auto &one : programs) {
        const auto program = one.toMap();
        const auto sources = program.value(u"sources"_s).toList();
        for (const auto &source : sources) {
            const auto pick = source.toMap().value(u"pick"_s).toString();
            m_names.insert(pick, program.value(u"name"_s).toString());
            if (const auto icon = program.value(u"icon"_s).toString(); !icon.isEmpty()) {
                m_icons.insert(pick, icon);
            }
        }
    }
}

void Store::ask(const QString &path, const QByteArray &body, const Reader &reader)
{
    QNetworkRequest request(QUrl(m_server + path));
    request.setTransferTimeout(12'000);
    request.setHeader(QNetworkRequest::UserAgentHeader, u"Pi-Deck/%1"_s.arg(QCoreApplication::applicationVersion()));
    if (!body.isEmpty()) {
        request.setHeader(QNetworkRequest::ContentTypeHeader, u"application/json"_s);
    }
    auto *reply = body.isEmpty() ? m_network.get(request) : m_network.post(request, body);
    connect(reply, &QNetworkReply::finished, this, [this, reply, reader] {
        reply->deleteLater();
        const int status = reply->attribute(QNetworkRequest::HttpStatusCodeAttribute).toInt();
        // "Not found" is an answer too.
        setOffline(status == 0 || status >= 500);
        // Nobody sends that much about programs.
        reader(status == 200 ? reply->read(8 * 1024 * 1024) : QByteArray(), status);
    });
}

void Store::setOffline(bool offline)
{
    if (offline != m_offline) {
        m_offline = offline;
        Q_EMIT offlineChanged();
    }
}

void Store::setBusy(bool busy)
{
    if (busy != m_busy) {
        m_busy = busy;
        Q_EMIT busyChanged();
    }
}

// ------------------------------------------------------------------ browsing

void Store::browse(const QString &name)
{
    begin();
    const int round = ++m_browsing;
    m_area = name;
    m_shelves.clear();
    if (Session::isSimulated()) {
        const auto all = inventedPrograms();
        remember(all);
        if (name == "new"_L1) {
            m_shelves << QVariantMap{{u"kind"_s, u"trending"_s}, {u"programs"_s, all.mid(0, 6)}} << QVariantMap{{u"kind"_s, u"popular"_s}, {u"programs"_s, all.mid(4, 6)}};
        } else if (!area(name).debian.isEmpty()) {
            m_shelves << QVariantMap{{u"kind"_s, u"flathub"_s}, {u"programs"_s, all.mid(4, 3)}} << QVariantMap{{u"kind"_s, u"debian"_s}, {u"programs"_s, all.mid(7, 3)}};
        }
        Q_EMIT shelvesChanged();
        return;
    }
    Q_EMIT shelvesChanged();
    if (const auto debian = area(name).debian; !debian.isEmpty()) {
        QMetaObject::invokeMethod(m_shelf, [shelf = m_shelf, round, debian] { shelf->browse(round, debian); });
    }
    browseFlathub(name);
}

void Store::browseFlathub(const QString &name)
{
    struct Question
    {
        QString kind;
        QString path;
    };
    QList<Question> questions;
    if (name == "new"_L1) {
        questions = {{u"trending"_s, u"/collection/trending"_s}, {u"popular"_s, u"/collection/popular"_s}, {u"fresh"_s, u"/collection/recently-added"_s}};
    } else {
        const auto categories = area(name).flathub;
        for (const auto &category : categories) {
            questions << Question{u"flathub"_s, u"/collection/category/"_s + category};
        }
    }
    for (const auto &question : std::as_const(questions)) {
        const auto path = question.path + u"?page=1&per_page=%1&locale=%2"_s.arg(perPage).arg(m_language);
        const auto kept = m_kept.constFind(path);
        if (kept != m_kept.cend() && QDateTime::currentSecsSinceEpoch() - kept->when < fresh) {
            putShelf(question.kind, kept->programs);
            continue;
        }
        ask(path, {}, [this, path, kind = question.kind, round = m_browsing](const QByteArray &answer, int) {
            const auto programs = shelf::readHits(answer, shelf::architecture());
            if (!programs.isEmpty()) {
                m_kept.insert(path, {QDateTime::currentSecsSinceEpoch(), programs});
            }
            if (round == m_browsing) {
                putShelf(kind, programs);
            }
        });
    }
}

void Store::putShelf(const QString &kind, const QVariantList &programs)
{
    if (programs.isEmpty()) {
        return;
    }
    remember(programs);
    // They come in any order, but have their places.
    static const QStringList places{u"trending"_s, u"popular"_s, u"fresh"_s, u"flathub"_s, u"debian"_s};
    const auto place = [](const QVariant &shelf) { return places.indexOf(shelf.toMap().value(u"kind"_s).toString()); };
    auto all = kind == "flathub"_L1 ? byPopularity(programs) : programs;
    const auto same = std::find_if(m_shelves.begin(), m_shelves.end(), [&kind](const QVariant &shelf) { return shelf.toMap().value(u"kind"_s) == kind; });
    if (same != m_shelves.end()) {
        // Several categories of Flathub share one shelf.
        if (kind == "flathub"_L1) {
            all = byPopularity(shelf::append(same->toMap().value(u"programs"_s).toList(), programs));
        }
        *same = QVariantMap{{u"kind"_s, kind}, {u"programs"_s, all}};
    } else {
        const QVariant shelf = QVariantMap{{u"kind"_s, kind}, {u"programs"_s, all}};
        m_shelves.insert(std::upper_bound(m_shelves.begin(), m_shelves.end(), shelf, [&place](const QVariant &a, const QVariant &b) { return place(a) < place(b); }), shelf);
    }
    Q_EMIT shelvesChanged();
}

// ----------------------------------------------------------------- searching

void Store::search(const QString &words)
{
    begin();
    const auto trimmed = words.simplified().left(80);
    if (trimmed == m_words) {
        return;
    }
    m_words = trimmed;
    if (trimmed.size() < 2) {
        m_typing.stop();
        m_patience.stop();
        ++m_searching;
        m_found.clear();
        m_packages.clear();
        m_foundFor.clear();
        setBusy(false);
        Q_EMIT foundChanged();
        return;
    }
    setBusy(true);
    m_typing.start();
}

void Store::searchNow()
{
    const int round = ++m_searching;
    m_ownThere = m_othersThere = m_composed = false;
    m_own.clear();
    m_others.clear();
    if (Session::isSimulated()) {
        const auto all = inventedPrograms();
        for (const auto &one : all) {
            const auto program = one.toMap();
            if (program.value(u"name"_s).toString().contains(m_words, Qt::CaseInsensitive) || program.value(u"about"_s).toString().contains(m_words, Qt::CaseInsensitive)) {
                m_own << program;
            }
        }
        m_ownThere = m_othersThere = true;
        compose();
        return;
    }
    m_patience.start();
    QMetaObject::invokeMethod(m_shelf, [shelf = m_shelf, round, words = m_words] { shelf->search(round, words); });
    const QJsonObject question{{u"query"_s, m_words},
                               {u"filters"_s, QJsonArray{QJsonObject{{u"filterType"_s, u"arches"_s}, {u"value"_s, shelf::architecture()}}}},
                               {u"hits_per_page"_s, perPage},
                               {u"page"_s, 1}};
    ask(u"/search?locale="_s + m_language, QJsonDocument(question).toJson(QJsonDocument::Compact), [this, round](const QByteArray &answer, int) {
        if (round != m_searching) {
            return;
        }
        m_others = shelf::readHits(answer, shelf::architecture());
        m_othersThere = true;
        compose();
    });
}

void Store::compose()
{
    const bool all = m_ownThere && m_othersThere;
    // One list at once is calmer than one that jumps when the other half comes.
    if (!m_ownThere || (!all && m_patience.isActive())) {
        return;
    }
    if (m_composed) {
        m_found = shelf::append(m_found, m_others);
    } else {
        m_found = shelf::merge(m_own, m_others, m_words);
        if (m_foundFor != m_words) {
            m_packages.clear();
        }
        m_foundFor = m_words;
        m_composed = true;
    }
    remember(m_found);
    if (all) {
        m_patience.stop();
        setBusy(false);
    }
    Q_EMIT foundChanged();
}

/// Tools without a description of their own, most of them for the terminal.
void Store::findPackages()
{
    if (m_process) {
        m_process->disconnect(this);
        m_process->kill();
        connect(m_process, &QProcess::finished, m_process, &QObject::deleteLater);
    }
    QStringList arguments{u"search"_s, u"--names-only"_s, u"--"_s};
    const auto words = m_words.toLower().split(u' ', Qt::SkipEmptyParts);
    for (const auto &word : words) {
        arguments << QRegularExpression::escape(word);
    }
    m_process = new QProcess(this);
    auto *process = m_process;
    connect(process, &QProcess::errorOccurred, this, [this, process](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart) {
            m_process = nullptr;
            process->deleteLater();
        }
    });
    connect(process, &QProcess::finished, this, [this, process, round = m_searching] {
        m_process = nullptr;
        process->deleteLater();
        if (round != m_searching) {
            return;
        }
        m_packages = shelf::readPackages(QString::fromUtf8(process->readAllStandardOutput()), m_words, m_ownPackages, mostPackages);
        remember(m_packages);
        Q_EMIT foundChanged();
    });
    process->start(u"apt-cache"_s, arguments, QIODevice::ReadOnly);
}

// --------------------------------------------------------------- one program

void Store::open(const QVariantMap &program)
{
    begin();
    const int round = ++m_opened;
    m_sheet = program;
    m_sheet.insert(u"ready"_s, false);
    remember({program});
    if (Session::isSimulated()) {
        const bool german = QLocale().language() == QLocale::German;
        m_sheet.insert(u"text"_s,
                       german ? u"<p>Ein erfundenes Programm für die Simulation. Hier steht, was es kann und für wen es gedacht ist.</p><ul><li>Läuft auch ohne Internet</li><li>Für Finger und Tastatur</li></ul>"_s
                              : u"<p>An invented program for the simulation. This is where it says what it does and whom it is made for.</p><ul><li>Runs without the internet too</li><li>For fingers and keyboards</li></ul>"_s);
        QVariantList pictures;
        for (const auto &name : {u"sea"_s, u"aurora"_s, u"desk"_s}) {
            const auto address = u"qrc:/images/%1.jpg"_s.arg(name);
            pictures << QVariantMap{{u"small"_s, address}, {u"large"_s, address}, {u"text"_s, QString()}};
        }
        m_sheet.insert(u"pictures"_s, pictures);
        m_sheet.insert(u"home"_s, u"https://example.org"_s);
        m_sheet.insert(u"licence"_s, u"GPL-3.0-or-later"_s);
        m_sheet.insert(u"free"_s, true);
        auto sources = m_sheet.value(u"sources"_s).toList();
        for (auto &source : sources) {
            auto map = source.toMap();
            const bool debian = map.value(u"pick"_s).toString().startsWith("apt:"_L1);
            map.insert(u"version"_s, debian ? u"2.4.1"_s : u"2.6.0"_s);
            map.insert(u"download"_s, debian ? 21e6 : 148e6);
            map.insert(u"disk"_s, debian ? 87e6 : 512e6);
            source = map;
        }
        m_sheet.insert(u"sources"_s, sources);
        m_sheet.insert(u"ready"_s, true);
        Q_EMIT sheetChanged();
        return;
    }
    Q_EMIT sheetChanged();

    QString package;
    QString flatpak;
    const auto sources = program.value(u"sources"_s).toList();
    for (const auto &one : sources) {
        const auto pick = one.toMap().value(u"pick"_s).toString();
        (pick.startsWith("apt:"_L1) ? package : flatpak) = pick;
    }
    const auto id = program.value(u"id"_s).toString();
    // The other side may have it as well, even if nobody has asked there yet.
    m_open = 1;
    QMetaObject::invokeMethod(m_shelf, [shelf = m_shelf, round, package, id] { shelf->describe(round, package, id); });
    if (program.value(u"package"_s).toBool()) {
        ++m_open;
        readPackage(program.value(u"name"_s).toString());
    }
    m_flathubAsked = false;
    openFlathub(flatpak.isEmpty() ? id : flatpak.mid(8));
    if (const auto first = package.isEmpty() ? flatpak : package; !first.isEmpty()) {
        QMetaObject::invokeMethod(m_shelf, [shelf = m_shelf, round, first] { shelf->findStarts(round, first); });
    }
}

void Store::close()
{
    ++m_opened;
    m_sheet.clear();
    Q_EMIT sheetChanged();
}

void Store::done(int parts)
{
    m_open -= parts;
    if (m_open <= 0 && !m_sheet.value(u"ready"_s).toBool()) {
        m_sheet.insert(u"ready"_s, true);
        Q_EMIT sheetChanged();
    }
}

void Store::openFlathub(QString id)
{
    if (id.endsWith(".desktop"_L1)) {
        id.chop(8);
    }
    if (!flathubId(id)) {
        return;
    }
    m_flathubAsked = true;
    ++m_open;
    ask(u"/appstream/%1?locale=%2"_s.arg(id, m_language), {}, [this, id, round = m_opened](const QByteArray &answer, int) {
        if (round != m_opened) {
            return;
        }
        const auto sheet = shelf::readSheet(answer);
        if (sheet.isEmpty()) {
            done();
            return;
        }
        ask(u"/summary/"_s + id, {}, [this, sheet, round](const QByteArray &about, int) {
            if (round != m_opened) {
                return;
            }
            const auto size = shelf::readSize(about, shelf::architecture());
            if (!size.isEmpty()) {
                auto more = sheet;
                auto source = sheet.value(u"sources"_s).toList().first().toMap();
                source.insert(size);
                more.insert(u"sources"_s, QVariantList{source});
                addToSheet(more);
            }
            done();
        });
    });
}

void Store::readPackage(const QString &name)
{
    auto *process = new QProcess(this);
    const auto finish = [this, process, name, round = m_opened] {
        process->deleteLater();
        if (round != m_opened) {
            return;
        }
        auto sheet = shelf::readPackage(QString::fromUtf8(process->readAllStandardOutput()));
        if (!sheet.isEmpty()) {
            QVariantMap source{{u"pick"_s, u"apt:"_s + name}};
            for (const auto &key : {u"version"_s, u"download"_s, u"disk"_s}) {
                source.insert(key, sheet.take(key));
            }
            sheet.insert(u"sources"_s, QVariantList{source});
            addToSheet(sheet);
        }
        done();
    };
    connect(process, &QProcess::errorOccurred, this, [finish](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart) {
            finish();
        }
    });
    connect(process, &QProcess::finished, this, finish);
    process->start(u"apt-cache"_s, {u"show"_s, u"--no-all-versions"_s, u"--"_s, name}, QIODevice::ReadOnly);
}

/// What is there stays, only the sources are put together.
void Store::addToSheet(const QVariantMap &more)
{
    if (more.isEmpty()) {
        return;
    }
    for (auto it = more.cbegin(); it != more.cend(); ++it) {
        if (it.key() == "sources"_L1) {
            continue;
        }
        const auto own = m_sheet.value(it.key());
        const bool empty = !own.isValid() || (own.typeId() == QMetaType::QString && own.toString().isEmpty())
            || (own.typeId() == QMetaType::QVariantList && own.toList().isEmpty());
        if (empty) {
            m_sheet.insert(it.key(), it.value());
        }
    }
    auto sources = m_sheet.value(u"sources"_s).toList();
    const auto others = more.value(u"sources"_s).toList();
    for (const auto &one : others) {
        const auto other = one.toMap();
        const auto pick = other.value(u"pick"_s).toString();
        const auto same = std::find_if(sources.begin(), sources.end(), [&pick](const QVariant &s) { return s.toMap().value(u"pick"_s) == pick; });
        if (same != sources.end()) {
            auto map = same->toMap();
            map.insert(other);
            *same = map;
        } else if (pick.startsWith("apt:"_L1)) {
            sources.prepend(other);
        } else {
            sources.append(other);
        }
    }
    m_sheet.insert(u"sources"_s, sources);
    remember({m_sheet});
    Q_EMIT sheetChanged();
}
