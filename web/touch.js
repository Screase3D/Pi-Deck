// A touch pad, keys and a line to write in.
const TAP = 220;
const STILL = 9;

export function openTouch(root, line) {
  const surface = root.querySelector("#surface");
  const write = root.querySelector("#write");
  const stop = new AbortController();
  const on = (target, type, act, options = {}) => target.addEventListener(type, act, { signal: stop.signal, ...options });
  const buzz = ms => navigator.vibrate?.(ms);

  // Movements are collected and sent once per picture.
  let move = { x: 0, y: 0 };
  let roll = { x: 0, y: 0 };
  let due = 0;
  function soon() {
    due ||= requestAnimationFrame(() => {
      due = 0;
      if (move.x || move.y)
        line.send({ t: "move", ...move });
      if (roll.x || roll.y)
        line.send({ t: "scroll", ...roll });
      move = { x: 0, y: 0 };
      roll = { x: 0, y: 0 };
    });
  }

  const fingers = new Map();
  let most = 0;
  let began = 0;
  let far = false;
  let lastTap = 0;
  let dragging = false;
  let hold = 0;
  function drag(yes) {
    if (dragging === yes)
      return;
    dragging = yes;
    surface.classList.toggle("held", yes);
    line.send({ t: "button", b: "left", d: yes });
    if (yes)
      buzz(15);
  }
  on(surface, "pointerdown", event => {
    event.preventDefault();
    document.activeElement?.blur?.();
    surface.setPointerCapture(event.pointerId);
    fingers.set(event.pointerId, { x: event.clientX, y: event.clientY, fromX: event.clientX, fromY: event.clientY });
    if (fingers.size === 1) {
      most = 0;
      began = event.timeStamp;
      far = false;
      // A tap and then a finger that stays, like on a notebook.
      if (event.timeStamp - lastTap < 280)
        hold = setTimeout(() => drag(true), 90);
    }
    most = Math.max(most, fingers.size);
  });
  on(surface, "pointermove", event => {
    const finger = fingers.get(event.pointerId);
    if (!finger)
      return;
    const x = event.clientX - finger.x;
    const y = event.clientY - finger.y;
    finger.x = event.clientX;
    finger.y = event.clientY;
    if (Math.hypot(finger.x - finger.fromX, finger.y - finger.fromY) > STILL) {
      far = true;
      if (hold && !dragging && most === 1) {
        clearTimeout(hold);
        hold = 0;
        drag(true);
      }
    }
    if (!far)
      return;
    if (fingers.size >= 2) {
      roll.x -= x / fingers.size / 28;
      roll.y += y / fingers.size / 28;
    } else if (most === 1) {
      // The deck speeds up quick movements itself, this only makes up for
      // the small surface.
      move.x += x * 1.6;
      move.y += y * 1.6;
    }
    soon();
  });
  const up = event => {
    if (!fingers.delete(event.pointerId) || fingers.size > 0)
      return;
    clearTimeout(hold);
    hold = 0;
    if (dragging) {
      drag(false);
      lastTap = 0;
      return;
    }
    if (far || event.type !== "pointerup" || event.timeStamp - began > TAP)
      return;
    const button = most === 1 ? "left" : most === 2 ? "right" : "middle";
    line.send({ t: "button", b: button, d: true });
    line.send({ t: "button", b: button, d: false });
    buzz(8);
    lastTap = button === "left" ? event.timeStamp : 0;
  };
  on(surface, "pointerup", up);
  on(surface, "pointercancel", up);

  for (const button of root.querySelectorAll("[data-button]")) {
    const press = down => event => {
      event.preventDefault();
      if (button.classList.contains("on") === down)
        return;
      button.classList.toggle("on", down);
      line.send({ t: "button", b: button.dataset.button, d: down });
      if (down)
        buzz(8);
    };
    on(button, "pointerdown", event => {
      button.setPointerCapture(event.pointerId);
      press(true)(event);
    });
    on(button, "pointerup", press(false));
    on(button, "pointercancel", press(false));
  }

  // Ctrl and its friends stay down for the next key.
  const mods = [...root.querySelectorAll("[data-mod]")];
  const held = () => mods.filter(m => m.classList.contains("on")).map(m => m.dataset.mod);
  const release = () => mods.forEach(m => m.classList.remove("on"));
  for (const mod of mods)
    on(mod, "click", () => mod.classList.toggle("on"));
  function tap(key) {
    line.send({ t: "tap", k: [...held(), key].join("+") });
    release();
    buzz(6);
  }
  for (const button of root.querySelectorAll("[data-tap]")) {
    // The keyboard of the phone stays where it is.
    on(button, "pointerdown", event => event.preventDefault());
    on(button, "click", () => tap(button.dataset.tap));
  }

  // What is written goes over letter by letter. Keyboards of phones change
  // whole words at once, so this compares instead of listening to keys.
  let sent = "";
  let writing = false;
  function pass() {
    const text = write.value;
    let same = 0;
    while (same < sent.length && same < text.length && sent[same] === text[same])
      same++;
    // Never half of a letter that takes two places.
    if (same > 0 && /[\ud800-\udbff]/.test(text[same - 1]))
      same--;
    const gone = [...sent.slice(same)].length;
    const fresh = text.slice(same);
    for (let i = 0; i < gone; i++)
      line.send({ t: "tap", k: "backspace" });
    if (fresh) {
      const mod = held();
      if (mod.length > 0 && /^[a-z0-9]$/i.test(fresh)) {
        line.send({ t: "tap", k: [...mod, fresh.toLowerCase()].join("+") });
        release();
        write.value = sent = text.slice(0, same);
        return;
      }
      line.send({ t: "text", s: fresh });
    }
    sent = text;
  }
  on(write, "compositionstart", () => { writing = true; });
  on(write, "compositionend", () => { writing = false; pass(); });
  // Most keyboards of Android compose all the time, waiting would hold
  // everything back until the next word.
  on(write, "input", pass);
  on(write, "keydown", event => {
    if (event.key === "Enter") {
      event.preventDefault();
      pass();
      tap("enter");
      write.value = sent = "";
    } else if (event.key === "Backspace" && write.value === "") {
      tap("backspace");
    }
  });
  on(write, "blur", () => { write.value = sent = ""; });

  return {
    close() {
      if (dragging)
        drag(false);
      cancelAnimationFrame(due);
      stop.abort();
      release();
    },
  };
}
