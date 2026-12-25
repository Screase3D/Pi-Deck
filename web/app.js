// The page that brings the deck to a phone or a computer.
import { words, inGerman } from "/words.js";
import { Line } from "/line.js";
import { openTouch } from "/touch.js";
import { openPad } from "/pad.js";
import { openScreen } from "/screen.js";

const $ = id => document.getElementById(id);
document.documentElement.lang = inGerman ? "de" : "en";
for (const one of document.querySelectorAll("[data-t]"))
  one.textContent = words[one.dataset.t];
for (const [query, text] of [["[data-button=left]", "left"], ["[data-button=right]", "right"], ["[data-mod=ctrl]", "ctrl"]])
  document.querySelector(query).textContent = words[text];
$("write").placeholder = words.write;

function remember(key, value) {
  try {
    if (value === undefined)
      return localStorage.getItem(key);
    localStorage.setItem(key, value);
  } catch { /* A private window, then it starts anew. */ }
  return null;
}

// ------------------------------------------------------------- coming in

const browser = () => {
  const agent = navigator.userAgent;
  const name = /Edg\//.test(agent) ? "Edge" : /Firefox\//.test(agent) ? "Firefox" : /Chrome\//.test(agent) ? "Chrome" : /Safari\//.test(agent) ? "Safari" : "Browser";
  const place = /Android/.test(agent) ? "Android" : /iPhone/.test(agent) ? "iPhone" : /iPad/.test(agent) ? "iPad" : /Windows/.test(agent) ? "Windows" : /Mac OS/.test(agent) ? "Mac" : /Linux/.test(agent) ? "Linux" : "";
  return place ? `${name}, ${place}`.replace(",", " -") : name;
};

async function knock(secret) {
  const answer = await fetch("/api/enter", { method: "POST", body: JSON.stringify({ secret, name: browser(), stay: $("stay").checked }) });
  if (answer.ok)
    return "";
  const why = await answer.json().catch(() => ({}));
  return why.wait ? words.wait(why.wait) : words.wrong;
}

function ask() {
  leaveAll();
  $("top").hidden = true;
  $("enter").hidden = false;
  $("code").focus();
}

$("code").addEventListener("input", () => {
  const digits = $("code").value.replace(/\D/g, "").slice(0, 6);
  $("code").value = digits.length > 3 ? digits.slice(0, 3) + " " + digits.slice(3) : digits;
  $("wrong").textContent = "";
  if (digits.length === 6)
    $("enter").querySelector("form").requestSubmit();
});
$("enter").querySelector("form").addEventListener("submit", async event => {
  event.preventDefault();
  if ($("code").value.length < 7)
    return;
  const fault = await knock($("code").value).catch(() => words.gone);
  $("code").value = "";
  $("wrong").textContent = fault;
  if (!fault)
    await begin();
});

// ----------------------------------------------------------------- views

let line = null;
let open = null;
const views = {
  screen: () => openScreen($("screen"), line, ask),
  touch: () => openTouch($("touch"), line),
  pad: () => openPad($("pad"), line, () => show("touch")),
};

function leaveAll() {
  open?.close();
  open = null;
  line?.close();
  line = null;
  for (const name of Object.keys(views))
    $(name).hidden = true;
}

function show(name) {
  open?.close();
  for (const other of Object.keys(views))
    $(other).hidden = other !== name;
  for (const button of $("views").children)
    button.classList.toggle("here", button.dataset.view === name);
  document.body.classList.toggle("padding", name === "pad");
  remember("view", name);
  open = views[name]();
}

for (const button of $("views").children)
  button.addEventListener("click", () => show(button.dataset.view));

function learn(facts) {
  if (/^#[0-9a-f]{6}$/i.test(facts.accent ?? ""))
    document.documentElement.style.setProperty("--accent", facts.accent);
  const player = facts.player ?? {};
  $("playing").hidden = !player.available;
  $("title").children[0].textContent = player.title ?? "";
  $("title").children[1].textContent = player.artist ?? "";
  $("play").classList.toggle("on", !!player.playing);
  $("mute").classList.toggle("on", !!facts.muted);
  if (typeof facts.clip === "string")
    open?.clip?.(facts.clip);
}

async function begin() {
  const me = await fetch("/api/me").catch(() => null);
  if (!me)
    return lost(true);
  if (me.status === 401)
    return ask();
  const facts = await me.json();
  document.title = facts.deck ? `${facts.deck} – Pi-Deck` : "Pi-Deck";
  $("who").textContent = facts.deck || "Pi-Deck";
  $("enter").hidden = true;
  $("top").hidden = false;
  lost(false);
  line?.close();
  line = new Line(learn, lost, ask);
  const small = matchMedia("(pointer: coarse)").matches && Math.min(innerWidth, innerHeight) < 600;
  show(views[remember("view")] ? remember("view") : small ? "touch" : "screen");
}

let again = 0;
function lost(yes) {
  $("lost").hidden = !yes;
  clearTimeout(again);
  if (yes && !line)
    again = setTimeout(begin, 2500);
}

// ------------------------------------------------------- things to press

document.addEventListener("click", event => {
  const go = event.target.closest("[data-go]");
  if (!go || !line)
    return;
  line.send({ t: "go", a: go.dataset.go });
  $("menu").close();
});
for (const button of document.querySelectorAll("[data-media]"))
  button.addEventListener("click", () => line?.send({ t: "media", a: button.dataset.media }));
for (const button of document.querySelectorAll("[data-volume]"))
  button.addEventListener("click", () => line?.send({ t: "volume", v: Number(button.dataset.volume) }));
$("more").addEventListener("click", () => $("menu").showModal());
$("close").addEventListener("click", () => $("menu").close());
$("forget").addEventListener("click", async () => {
  $("menu").close();
  await fetch("/api/leave", { method: "POST" }).catch(() => {});
  ask();
});
document.addEventListener("contextmenu", event => event.preventDefault());

// The code on the screen of the deck carries a key, behind the hash so that it
// never shows up in an address the browser sends or keeps.
const key = new URLSearchParams(location.hash.slice(1)).get("k");
if (key) {
  history.replaceState(null, "", "/");
  await knock(key).catch(() => {});
}
await begin();
