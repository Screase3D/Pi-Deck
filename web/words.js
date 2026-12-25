// What the page says. English is the original.
const english = {
  screen: "Screen", touch: "Touchpad", pad: "Controller", hello: "Who is there?",
  where: "The number is on your deck, on the page “Remote”.", stay: "Remember this device", enter: "Come in",
  wrong: "That was not the number. Look again.", wait: s => `Too many attempts. Go on in ${s} s, with the new number.`,
  gone: "The deck does not answer.", paste: "Text", full: "Full screen",
  surface: "One finger moves, a tap clicks. Two fingers scroll, tapping with two is the right button. Tap and hold to drag.",
  left: "Left", right: "Right", ctrl: "Ctrl", write: "Type here …", turn: "Turn the phone sideways to play.",
  quickmenu: "Open the quick menu", leave: "Forget this device", close: "Close",
  pasteTitle: "Text for the deck", pasteText: "It goes to the clipboard of the deck. Insert it there with Ctrl + V.", send: "Send",
  lost: "Connection lost", again: "Trying again …",
  missing: "The deck cannot show its screen yet.\nA program is missing, the page “Remote” on the deck installs it.",
  broken: "The screen cannot be shown right now.", looking: "Fetching the screen …",
};
const german = {
  screen: "Bildschirm", touch: "Touchpad", pad: "Controller", hello: "Wer ist da?",
  where: "Die Zahl steht auf deinem Deck, auf der Seite „Fernzugriff“.", stay: "Dieses Gerät merken", enter: "Hereinkommen",
  wrong: "Das war nicht die Zahl. Schau noch einmal nach.", wait: s => `Zu viele Versuche. Weiter in ${s} s, mit der neuen Zahl.`,
  gone: "Das Deck antwortet nicht.", paste: "Text", full: "Vollbild",
  surface: "Ein Finger bewegt, Tippen klickt. Zwei Finger scrollen, mit zweien tippen ist die rechte Taste. Tippen und halten zum Ziehen.",
  left: "Links", right: "Rechts", ctrl: "Strg", write: "Hier schreiben …", turn: "Dreh das Handy zum Spielen quer.",
  quickmenu: "Schnellmenü öffnen", leave: "Dieses Gerät vergessen", close: "Schließen",
  pasteTitle: "Text für das Deck", pasteText: "Er landet in der Zwischenablage des Decks. Füge ihn dort mit Strg + V ein.", send: "Senden",
  lost: "Verbindung weg", again: "Neuer Versuch …",
  missing: "Das Deck kann seinen Bildschirm noch nicht zeigen.\nEs fehlt ein Programm, die Seite „Fernzugriff“ auf dem Deck holt es.",
  broken: "Der Bildschirm lässt sich gerade nicht zeigen.", looking: "Hole den Bildschirm …",
};
export const inGerman = navigator.language.toLowerCase().startsWith("de");
export const words = inGerman ? german : english;
