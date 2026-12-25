// The channel for everything small: movements, keys, the player.
export class Line {
  #socket = null;
  #over = false;
  #timer = 0;
  #tries = 0;

  constructor(learn, lost, ask) {
    this.learn = learn;
    this.lost = lost;
    this.ask = ask;
    this.#open();
  }

  #open() {
    const socket = new WebSocket(`wss://${location.host}/ws/hand`);
    this.#socket = socket;
    socket.onopen = () => {
      this.#tries = 0;
      this.lost(false);
    };
    socket.onmessage = event => {
      try {
        this.learn(JSON.parse(event.data));
      } catch { /* Of a newer deck, the page will be new as well soon. */ }
    };
    socket.onclose = async event => {
      if (this.#over || socket !== this.#socket)
        return;
      if (event.code === 4003)
        return this.ask();
      this.lost(true);
      // It may have forgotten this device while nobody was listening.
      const me = await fetch("/api/me").catch(() => null);
      if (this.#over)
        return;
      if (me?.status === 401)
        return this.ask();
      this.#timer = setTimeout(() => this.#open(), Math.min(4000, 400 * 2 ** this.#tries++));
    };
  }

  send(deed) {
    if (this.#socket?.readyState === WebSocket.OPEN)
      this.#socket.send(JSON.stringify(deed));
  }

  close() {
    this.#over = true;
    clearTimeout(this.#timer);
    this.#socket?.close();
  }
}
