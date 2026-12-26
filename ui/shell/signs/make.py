#!/usr/bin/env python3
"""Writes signs.txt from the emojibase-data package (npm pack emojibase-data).

usage: make.py <directory of the package>

One line per sign, with tabs between: group, sign, the five skin tones with
spaces between, words in German, words in English. The first word of a language
is the name, the others follow after a semicolon each.
"""

import json
import sys
from pathlib import Path

# What the font of Debian 13 can draw.
NEWEST = 16
GROUPS = {0: "smileys", 1: "people", 3: "nature", 4: "food", 5: "travel", 6: "activities", 7: "objects", 8: "symbols", 9: "flags"}

# Signs that are on no key, or on a hard one.
TEXT = """
„|Anführungszeichen unten;Gänsefüßchen;Zitat|quotation mark low;quote
“|Anführungszeichen oben;Gänsefüßchen;Zitat|left quotation mark;quote
”|Anführungszeichen englisch;Zitat|right quotation mark;quote
‚|halbes Anführungszeichen unten;Zitat|single quotation mark low;quote
‘|halbes Anführungszeichen oben;Zitat|left single quotation mark;quote
’|Apostroph;Auslassung|apostrophe;right single quotation mark
»|Guillemet rechts;Zitat;Pfeil|right guillemet;quote
«|Guillemet links;Zitat;Pfeil|left guillemet;quote
–|Halbgeviertstrich;Gedankenstrich;bis;Strich|en dash;range;line
—|Geviertstrich;Gedankenstrich;Strich|em dash;line
…|Auslassungspunkte;drei Punkte|ellipsis;three dots
•|Aufzählungspunkt;Liste;Punkt|bullet;list;dot
·|Mittelpunkt;Punkt|middle dot;dot
ä|ae;Umlaut|a umlaut
ö|oe;Umlaut|o umlaut
ü|ue;Umlaut|u umlaut
Ä|Ae groß;Umlaut|capital a umlaut
Ö|Oe groß;Umlaut|capital o umlaut
Ü|Ue groß;Umlaut|capital u umlaut
ß|Eszett;scharfes S|sharp s;eszett
ẞ|Eszett groß;scharfes S|capital sharp s;eszett
é|e mit Akut;Akzent;Französisch|e acute;accent;French
è|e mit Gravis;Akzent;Französisch|e grave;accent;French
ê|e mit Zirkumflex;Akzent;Französisch|e circumflex;accent;French
à|a mit Gravis;Akzent;Französisch|a grave;accent;French
á|a mit Akut;Akzent;Spanisch|a acute;accent;Spanish
ç|c mit Cedille;Französisch;Türkisch|c cedilla;French;Turkish
ñ|n mit Tilde;Spanisch|n tilde;Spanish
å|a mit Ring;Dänisch;Schwedisch|a ring;Danish;Swedish
ø|o mit Strich;Dänisch;Durchmesser|o slash;Danish;diameter
æ|ae Ligatur;Dänisch|ae ligature;Danish
œ|oe Ligatur;Französisch|oe ligature;French
€|Euro;Währung;Geld|euro;currency;money
£|Pfund;Währung;Geld|pound;currency;money
$|Dollar;Währung;Geld|dollar;currency;money
¥|Yen;Währung;Geld|yen;currency;money
¢|Cent;Währung;Geld|cent;currency;money
§|Paragraf;Gesetz|section;law
¶|Absatz|paragraph
©|Copyright;Urheberrecht|copyright
®|eingetragene Marke|registered
™|Marke;Trademark|trademark
№|Nummer|number
†|Kreuz;gestorben|dagger;died
°|Grad;Temperatur;Winkel|degree;temperature;angle
′|Minuten;Fuß;Strich|prime;minutes;feet
″|Sekunden;Zoll;Strich|double prime;seconds;inches
²|hoch zwei;Quadrat|squared;superscript two
³|hoch drei;Kubik|cubed;superscript three
¹|hoch eins|superscript one
½|ein halb;Bruch|one half;fraction
¼|ein Viertel;Bruch|one quarter;fraction
¾|drei Viertel;Bruch|three quarters;fraction
‰|Promille|per mille
×|mal;Multiplikation;Kreuz|times;multiplication
÷|geteilt;Division|divided;division
±|plus minus;Toleranz|plus minus;tolerance
−|minus;Subtraktion|minus;subtraction
≈|ungefähr;gleich;circa|almost equal;about
≠|ungleich|not equal
≤|kleiner gleich|less or equal
≥|größer gleich|greater or equal
∞|unendlich|infinity
√|Wurzel|square root
∑|Summe;Sigma|sum;sigma
π|Pi|pi
µ|Mikro;My|micro;mu
Ω|Ohm;Omega;Widerstand|ohm;omega;resistance
∆|Delta;Differenz;Dreieck|delta;difference;triangle
∅|leere Menge;Durchmesser;Durchschnitt|empty set;diameter;average
←|Pfeil links|left arrow
→|Pfeil rechts|right arrow
↑|Pfeil hoch;oben|up arrow
↓|Pfeil runter;unten|down arrow
↔|Pfeil beide;links rechts|left right arrow
⇒|Doppelpfeil;folgt|double arrow;implies
↵|Eingabe;Enter;Zeilenumbruch|return;enter
✓|Haken;richtig;erledigt|check mark;done;right
✗|Kreuz;falsch|ballot x;wrong
★|Stern voll|black star
☆|Stern leer|white star
♥|Herz schwarz;Karten|black heart;cards
♪|Note;Musik|note;music
☐|Kästchen leer;Aufgabe|empty box;task
☑|Kästchen mit Haken;Aufgabe|checked box;task
▶|Dreieck rechts;Wiedergabe|triangle right;play
■|Quadrat schwarz|black square
"""


def words(entry):
    seen = [entry["label"]]
    for tag in entry.get("tags", []):
        if tag.lower() not in (s.lower() for s in seen):
            seen.append(tag)
    return ";".join(s.replace(";", ",").replace("\t", " ") for s in seen)


def main():
    package = Path(sys.argv[1])
    german, english = (
        {e["hexcode"]: e for e in json.loads((package / language / "data.json").read_text())}
        for language in ("de", "en")
    )
    lines = []
    for code, entry in sorted(german.items(), key=lambda e: e[1].get("order", 0)):
        group = GROUPS.get(entry.get("group"))
        if group is None or not 0 < entry["version"] <= NEWEST:
            continue
        tones = [s["emoji"] for s in entry.get("skins", []) if isinstance(s.get("tone"), int)]
        if len(tones) != 5:
            tones = []
        lines.append("\t".join([group, entry["emoji"], " ".join(tones), words(entry), words(english[code])]))
    for line in TEXT.strip().splitlines():
        sign, de, en = line.split("|")
        lines.append("\t".join(["text", sign, "", de, en]))
    (Path(__file__).parent / "signs.txt").write_text("\n".join(lines) + "\n")
    print(len(lines), "signs")


if __name__ == "__main__":
    main()
