// Buttons for games. A thumb may slide from one to the next.
export function openPad(root, line, leave) {
  const board = root.querySelector("#board");
  const stop = new AbortController();
  const on = (target, type, act) => target.addEventListener(type, act, { signal: stop.signal, passive: false });
  const buttons = [...board.querySelectorAll("[data-b]")];
  const sticks = [...board.querySelectorAll("[data-stick]")];
  // Each finger is on a stick or on buttons.
  const fingers = new Map();
  let said = "";
  let due = 0;

  function under(x, y) {
    const hit = [];
    for (const button of buttons) {
      const box = button.getBoundingClientRect();
      // Close is enough, nobody looks at his thumbs.
      const room = Math.max(6, box.width * 0.16);
      if (x > box.left - room && x < box.right + room && y > box.top - room && y < box.bottom + room)
        hit.push(button.dataset.b);
    }
    return hit;
  }

  function tell() {
    const state = { t: "pad", b: [], l: [0, 0], r: [0, 0], p: [0, 0] };
    const down = new Set();
    for (const finger of fingers.values()) {
      if (finger.stick)
        state[finger.stick] = finger.at;
      else
        finger.hit.forEach(b => down.add(b));
    }
    state.p = [down.has("l2") ? 1 : 0, down.has("r2") ? 1 : 0];
    state.b = [...down].filter(b => b !== "l2" && b !== "r2").sort();
    for (const button of buttons)
      button.classList.toggle("on", down.has(button.dataset.b));
    cancelAnimationFrame(due);
    due = 0;
    const text = JSON.stringify(state);
    if (text !== said) {
      said = text;
      line.send(state);
    }
  }
  const soon = () => { due ||= requestAnimationFrame(tell); };

  function follow(finger, event) {
    if (!finger.stick) {
      const before = finger.hit.length;
      finger.hit = under(event.clientX, event.clientY);
      if (finger.hit.length > before)
        navigator.vibrate?.(6);
      return;
    }
    const box = finger.element.getBoundingClientRect();
    const radius = box.width / 2;
    let x = (event.clientX - box.left - radius) / (radius * 0.72);
    let y = (event.clientY - box.top - radius) / (radius * 0.72);
    const length = Math.hypot(x, y);
    if (length > 1) {
      x /= length;
      y /= length;
    }
    finger.at = [Math.round(x * 100) / 100, Math.round(y * 100) / 100];
    finger.element.firstElementChild.style.transform = `translate(${x * radius * 0.6}px, ${y * radius * 0.6}px)`;
  }

  on(root, "pointerdown", event => {
    if (event.target.closest("#leave-pad"))
      return;
    event.preventDefault();
    root.setPointerCapture(event.pointerId);
    const element = sticks.find(s => {
      const box = s.getBoundingClientRect();
      return Math.hypot(event.clientX - box.left - box.width / 2, event.clientY - box.top - box.height / 2) < box.width * 0.62;
    });
    const hit = under(event.clientX, event.clientY);
    const finger = element && hit.length === 0 ? { stick: element.dataset.stick, element, at: [0, 0] } : { hit: [] };
    element && finger.stick && element.classList.add("on");
    fingers.set(event.pointerId, finger);
    follow(finger, event);
    // At once, a short tap would be over before the next picture.
    tell();
  });
  on(root, "pointermove", event => {
    const finger = fingers.get(event.pointerId);
    if (!finger)
      return;
    follow(finger, event);
    soon();
  });
  const up = event => {
    const finger = fingers.get(event.pointerId);
    if (!finger)
      return;
    fingers.delete(event.pointerId);
    if (finger.stick) {
      finger.element.classList.remove("on");
      finger.element.firstElementChild.style.transform = "";
    }
    soon();
  };
  on(root, "pointerup", up);
  on(root, "pointercancel", up);
  on(root.querySelector("#leave-pad"), "click", leave);
  on(root, "touchstart", event => { if (!event.target.closest("#leave-pad")) event.preventDefault(); });

  // The game sees it before the first button.
  tell();
  let awake = null;
  const stay = () => navigator.wakeLock?.request("screen").then(lock => { awake = lock; }).catch(() => {});
  stay();
  on(document, "visibilitychange", () => { if (!document.hidden) stay(); });

  return {
    close() {
      cancelAnimationFrame(due);
      stop.abort();
      awake?.release().catch(() => {});
      line.send({ t: "pad-gone" });
      for (const button of buttons)
        button.classList.remove("on");
    },
  };
}
