#include "cores.h"

#include <QSysInfo>
#include <QtEndian>
#include <zlib.h>

using namespace Qt::StringLiterals;

namespace {

/// No core comes close to that.
constexpr quint32 largest = 256u << 20;

template<typename T>
T number(const QByteArray &data, qsizetype at)
{
    return at >= 0 && at + qsizetype(sizeof(T)) <= data.size() ? qFromLittleEndian<T>(data.constData() + at) : T(0);
}

} // namespace

QString cores::processor()
{
    const auto name = QSysInfo::buildCpuArchitecture();
    return name == "arm64"_L1 ? u"aarch64"_s : name == "x86_64"_L1 ? name : QString();
}

QByteArray cores::unpack(const QByteArray &archive, const QByteArray &name)
{
    // The list of files stands at the end.
    const auto end = archive.lastIndexOf("PK\5\6");
    if (end < 0) {
        return {};
    }
    auto at = qsizetype(number<quint32>(archive, end + 16));
    for (int left = number<quint16>(archive, end + 10); left > 0; --left) {
        if (archive.mid(at, 4) != "PK\1\2") {
            return {};
        }
        const auto method = number<quint16>(archive, at + 10);
        const auto check = number<quint32>(archive, at + 16);
        const auto packed = number<quint32>(archive, at + 20);
        const auto size = number<quint32>(archive, at + 24);
        const auto length = number<quint16>(archive, at + 28);
        const auto place = qsizetype(number<quint32>(archive, at + 42));
        const bool wanted = archive.mid(at + 46, length) == name;
        at += 46 + length + number<quint16>(archive, at + 30) + number<quint16>(archive, at + 32);
        if (!wanted) {
            continue;
        }
        const auto begin = place + 30 + number<quint16>(archive, place + 26) + number<quint16>(archive, place + 28);
        if (archive.mid(place, 4) != "PK\3\4" || size == 0 || size > largest || begin + qsizetype(packed) > archive.size()) {
            return {};
        }
        QByteArray data;
        if (method == 0 && packed == size) {
            data = archive.mid(begin, size);
        } else if (method == Z_DEFLATED) {
            data.resize(size);
            z_stream stream = {};
            if (inflateInit2(&stream, -15) != Z_OK) {
                return {};
            }
            stream.next_in = reinterpret_cast<Bytef *>(const_cast<char *>(archive.constData() + begin));
            stream.avail_in = packed;
            stream.next_out = reinterpret_cast<Bytef *>(data.data());
            stream.avail_out = size;
            const int result = inflate(&stream, Z_FINISH);
            const bool complete = result == Z_STREAM_END && stream.avail_out == 0;
            inflateEnd(&stream);
            if (!complete) {
                return {};
            }
        } else {
            return {};
        }
        return crc32(0, reinterpret_cast<const Bytef *>(data.constData()), size) == check ? data : QByteArray();
    }
    return {};
}

bool cores::isLibrary(const QByteArray &data)
{
    // Numbers from the ELF format: 64 bits, little endian, a shared library.
    const auto machine = processor() == "aarch64"_L1 ? 0xb7 : 0x3e;
    return data.startsWith("\177ELF\2\1") && number<quint16>(data, 16) == 3 && number<quint16>(data, 18) == machine;
}

namespace {

/// Name and value of a line, both empty for anything else.
std::pair<QString, QString> parts(const QString &line)
{
    const auto text = line.trimmed();
    const auto equals = text.indexOf(u'=');
    if (equals <= 0 || text.startsWith(u'#') || text.startsWith(u';')) {
        return {};
    }
    auto value = text.mid(equals + 1).trimmed();
    if (value.size() > 1 && value.startsWith(u'"') && value.endsWith(u'"')) {
        value = value.sliced(1, value.size() - 2);
    }
    return {text.first(equals).trimmed(), value.isNull() ? u""_s : value};
}

/// The name between the brackets, or nothing.
QString heading(const QString &line)
{
    const auto text = line.trimmed();
    return text.startsWith(u'[') && text.endsWith(u']') ? text.sliced(1, text.size() - 2) : QString();
}

} // namespace

QString settings::read(const QByteArray &text, const Wish &wish)
{
    QString section;
    const auto lines = QString::fromUtf8(text).split(u'\n');
    for (const auto &line : lines) {
        if (const auto name = heading(line); !name.isNull()) {
            section = name;
        } else if (const auto [key, value] = parts(line); key == wish.key && section == wish.section) {
            return value;
        }
    }
    return {};
}

QByteArray settings::write(const QByteArray &text, const QList<Wish> &wishes, Style style)
{
    auto lines = QString::fromUtf8(text).split(u'\n');
    for (const auto &wish : wishes) {
        const auto fresh = style == Style::Quoted ? u"%1 = \"%2\""_s.arg(wish.key, wish.value) : u"%1 = %2"_s.arg(wish.key, wish.value);
        QString section;
        qsizetype end = wish.section.isEmpty() ? lines.size() : -1;
        qsizetype found = -1;
        for (qsizetype i = 0; i < lines.size(); ++i) {
            if (const auto name = heading(lines[i]); !name.isNull()) {
                section = name;
            } else if (section == wish.section && parts(lines[i]).first == wish.key) {
                found = i;
                break;
            }
            if (!wish.section.isEmpty() && section == wish.section && !lines[i].trimmed().isEmpty()) {
                end = i + 1;
            }
        }
        const bool returns = found >= 0 && lines[found].endsWith(u'\r');
        if (wish.value.isNull()) {
            if (found >= 0) {
                lines.removeAt(found);
            }
        } else if (found >= 0) {
            lines[found] = returns ? fresh + u'\r' : fresh;
        } else if (end < 0) {
            // The section is new as well.
            if (!lines.last().isEmpty()) {
                lines << QString();
            }
            if (lines.size() > 1 && !lines[lines.size() - 2].isEmpty()) {
                lines.insert(lines.size() - 1, QString());
            }
            lines.insert(lines.size() - 1, u'[' + wish.section + u']');
            lines.insert(lines.size() - 1, fresh);
        } else {
            // Before the empty end of the last line.
            const bool last = end == lines.size() && lines.last().isEmpty();
            lines.insert(last ? end - 1 : end, fresh);
        }
    }
    return lines.join(u'\n').toUtf8();
}
