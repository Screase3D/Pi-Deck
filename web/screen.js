// The screen of the deck. noVNC draws it.
import RFB from "/novnc/core/rfb.js";
import { words } from "/words.js";

export function openScreen(root, line, ask) {
  const view = root.querySelector("#view");
  const hint = root.querySelector("#hint");
  const clip = document.getElementById("clip");
  const stop = new AbortController();
  const on = (target, type, act) => target.addEventListener(type, act, { signal: stop.signal });
  let rfb = null;
  let over = false;
  let timer = 0;
  let tries = 0;
  let known = "";

  const say = text => {
    hint.hidden = !text;
    hint.textContent = text;
  };

  function open() {
    say(words.looking);
    // noVNC does not pass on why the other side has closed.
    const socket = new WebSocket(`wss://${location.host}/ws/screen`, ["binary"]);
    let why = 0;
    socket.addEventListener("close", event => { why = event.code; });
    rfb = new RFB(view, socket, { shared: true });
    rfb.scaleViewport = true;
    rfb.background = "transparent";
    rfb.qualityLevel = 7;
    rfb.compressionLevel = 2;
    rfb.focusOnClick = true;
    rfb.addEventListener("connect", () => {
      tries = 0;
      say("");
      rfb.focus();
      offer();
    });
    rfb.addEventListener("disconnect", () => {
      rfb = null;
      if (over)
        return;
      if (why === 4003)
        return ask();
      say(why === 4001 ? words.missing : why === 4002 ? words.broken : words.looking);
      timer = setTimeout(open, Math.min(6000, 700 * 2 ** tries++));
    });
  }

  // What was copied here goes over, if the browser allows it.
  async function offer() {
    try {
      const state = await navigator.permissions.query({ name: "clipboard-read" });
      if (state.state === "denied")
        return;
      const text = await navigator.clipboard.readText();
      if (text && text !== known) {
        known = text;
        line.send({ t: "clip", s: text });
      }
    } catch { /* Firefox and Safari want to be asked, the button does that. */ }
  }
  on(window, "focus", offer);

  for (const button of root.querySelectorAll("[data-tap]")) {
    on(button, "click", () => {
      line.send({ t: "tap", k: button.dataset.tap });
      rfb?.focus();
    });
  }
  on(root.querySelector("#full"), "click", async () => {
    await (document.documentElement.requestFullscreen?.() ?? Promise.resolve()).catch(() => {});
    // Otherwise Esc and the Super key stay with this computer.
    navigator.keyboard?.lock?.(["Escape", "MetaLeft", "MetaRight", "AltLeft", "Tab"]).catch(() => {});
    rfb?.focus();
  });
  const top = document.getElementById("top");
  on(document, "fullscreenchange", () => {
    const full = !!document.fullscreenElement;
    top.hidden = full;
    root.classList.toggle("full", full);
  });

  const field = clip.querySelector("textarea");
  on(root.querySelector("#paste"), "click", () => {
    field.value = "";
    clip.showModal();
    field.focus();
  });
  on(clip.querySelector("#clip-close"), "click", () => clip.close());
  on(clip.querySelector("#clip-send"), "click", () => {
    known = field.value;
    line.send({ t: "clip", s: known });
    clip.close();
    rfb?.focus();
  });

  open();
  return {
    // Copied on the deck. Works as long as this window is in front.
    clip(text) {
      if (text === known)
        return;
      known = text;
      navigator.clipboard?.writeText(text).catch(() => {});
    },
    close() {
      over = true;
      clearTimeout(timer);
      stop.abort();
      if (clip.open)
        clip.close();
      if (document.fullscreenElement)
        document.exitFullscreen().catch(() => {});
      top.hidden = false;
      rfb?.disconnect();
      say("");
    },
  };
}
