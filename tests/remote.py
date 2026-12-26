#!/usr/bin/env python3
"""Visits the deck with a real browser, once as a computer and once as a phone.

  tests/remote.py LINK PICTURES command that runs something on the deck …

LINK is what the code on the screen of the deck says. Needs playwright and
Google Chrome."""
import re
import subprocess
import sys
import time

from playwright.sync_api import sync_playwright

link, pictures, *deck = sys.argv[1:]
key = re.search(r"#k=([0-9a-f]{32})$", link)
if not key:
    sys.exit(f"remote: this is no key: {link}")
address = "https://127.0.0.1:8476/"
ANDROID = "Mozilla/5.0 (Linux; Android 16; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Mobile Safari/537.36"


def on_deck(command, wait=True):
    process = subprocess.Popen([*deck, command], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, text=True)
    return process.communicate(timeout=60)[0] if wait else process


def check(what, truth, more=""):
    print(f"   {what}: {'ok' if truth else 'NO'} {more}".rstrip(), flush=True)
    if not truth:
        sys.exit(f"remote: {what}")


def until(question, seconds=15):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        answer = question()
        if answer:
            return answer
        time.sleep(0.5)
    return question()


def typed():
    return on_deck("cat typed.txt 2>/dev/null")


SESSION = "export XDG_RUNTIME_DIR=/run/user/$(id -u) WAYLAND_DISPLAY=wayland-0;"

with sync_playwright() as play:
    chrome = play.chromium.launch(channel="chrome", args=["--no-proxy-server"])
    computer = chrome.new_context(ignore_https_errors=True, viewport={"width": 1100, "height": 760}, locale="de-DE",
                                  permissions=["clipboard-read", "clipboard-write"])
    page = computer.new_page()
    problems = []
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto("http://127.0.0.1:8476/")
    check("leads to the safe address", page.url == address, page.url)
    page.wait_for_selector("#enter:not([hidden])")
    page.fill("#code", "00000")
    check("nobody comes in without the code", page.request.get(address + "api/me").status == 401)
    page.goto("about:blank")
    page.goto(address + "#k=" + key[1])
    page.wait_for_selector("#screen:not([hidden]) canvas", timeout=20000)
    page.wait_for_selector("#hint", state="hidden", timeout=20000)
    check("the key is gone from the address", page.url == address, page.url)
    time.sleep(3)
    page.screenshot(path=f"{pictures}/browser.png")

    # A program that writes down what arrives.
    on_deck(f"{SESSION} rm -f typed.txt; nohup foot sh -c 'cat > typed.txt' >/dev/null 2>&1 &", wait=False)
    time.sleep(5)
    box = page.locator("#view canvas").bounding_box()
    page.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
    time.sleep(1)
    page.keyboard.type("vom pc")
    page.keyboard.press("Enter")
    check("a computer can type", until(lambda: "vom pc" in typed()), repr(typed()))
    page.screenshot(path=f"{pictures}/browser-program.png")
    page.click("#paste")
    page.fill("#clip textarea", "Grüße 😀")
    page.click("#clip-send")
    check("the clipboard goes over", until(lambda: "Grüße 😀" in on_deck(f"{SESSION} wl-paste -n")))
    on_deck(f"{SESSION} printf 'zurück ö' | wl-copy >/dev/null 2>&1")
    check("and back", until(lambda: page.evaluate("navigator.clipboard.readText()") == "zurück ö"))

    # The code changes with every guest, a phone in the same browser would be
    # let in by its cookie. So the computer hands its own on.
    phone = chrome.new_context(ignore_https_errors=True, viewport={"width": 390, "height": 780}, has_touch=True,
                               is_mobile=True, locale="de-DE", user_agent=ANDROID)
    phone.add_cookies(computer.cookies())
    hand = phone.new_page()
    hand.on("pageerror", lambda e: problems.append(str(e)))
    hand.goto(address)
    hand.wait_for_selector("#touch:not([hidden])")
    hand.locator("#write").press_sequentially("vom Handy äß 😀", delay=40)
    hand.keyboard.press("Enter")
    check("a phone can write", until(lambda: "vom Handy äß 😀" in typed()), repr(typed()))

    # What the kernel hears from the touch pad and the controller.
    listener = on_deck("sudo timeout 20 python3 hands.py", wait=False)
    time.sleep(3)
    surface = hand.locator("#surface").bounding_box()
    x, y = surface["x"] + 100, surface["y"] + 100
    hand.touchscreen.tap(x, y)
    # Playwright can only tap, so the drag comes from inside.
    hand.evaluate("""([x, y]) => {
        const surface = document.querySelector('#surface');
        const say = (type, x, y) => surface.dispatchEvent(new PointerEvent(type, { pointerId: 1, clientX: x, clientY: y, bubbles: true }));
        surface.setPointerCapture = () => {};
        say('pointerdown', x, y);
        for (let i = 1; i <= 20; i++) say('pointermove', x + 5 * i, y);
        say('pointerup', x + 100, y);
    }""", [x, y + 120])
    hand.set_viewport_size({"width": 844, "height": 390})
    hand.click("[data-view=pad]")
    time.sleep(2)
    hand.screenshot(path=f"{pictures}/phone-pad.png")
    south = hand.locator("[data-b=south]").bounding_box()
    hand.touchscreen.tap(south["x"] + south["width"] / 2, south["y"] + south["height"] / 2)
    time.sleep(1)
    heard = listener.communicate(timeout=60)[0]
    print("   " + heard.replace("\n", "\n   ").rstrip())
    for what in ("click", "right", "south"):
        check(f"the kernel hears: {what}", what in heard.split())
    # A large program opens in front of somebody's eyes.
    def picture():
        return page.evaluate("document.querySelector('#view canvas').toDataURL()")

    def seen():
        return page.evaluate("document.querySelector('#hint').hidden && document.querySelector('#lost').hidden")

    before = picture()
    server = on_deck("pgrep -x wayvnc").strip()
    on_deck(f"{SESSION} nohup chromium --ozone-platform=wayland --no-first-run --password-store=basic about:blank >chromium.txt 2>&1 &", wait=False)
    opened = until(lambda: picture() != before, 60)
    check("a browser opens on the deck", opened, "" if opened else on_deck("pgrep -a chromium | head -n 2; tail -n 12 chromium.txt; pgrep -a wayvnc"))
    for _ in range(20):
        time.sleep(1)
        if not seen():
            check("the picture stays", False)
    page.screenshot(path=f"{pictures}/browser-browser.png")
    check("nothing has crashed", on_deck("pgrep -x wayvnc").strip() == server)
    before = picture()
    box = page.locator("#view canvas").bounding_box()
    page.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
    page.keyboard.press("Control+t")
    page.keyboard.type("chrome://version")
    page.keyboard.press("Enter")
    check("and it moves", until(lambda: picture() != before))
    on_deck("pkill -x chromium; sleep 3")

    # What sends the picture stops answering, without ending.
    on_deck("pkill -STOP -x wayvnc")
    check("nobody waits forever", until(lambda: not seen(), 60))
    check("it comes back by itself", until(seen, 30))
    on_deck("pkill -STOP -x wayvnc")
    page.reload()
    page.wait_for_selector("#screen:not([hidden]) canvas", timeout=20000)
    check("so it does when the page is loaded again", until(seen, 30))
    before = picture()
    page.click("#keys-super")
    check("with a picture that moves", until(lambda: picture() != before))
    page.click("#keys-super")
    time.sleep(2)

    check("no errors on the page", not problems, "; ".join(problems))

    page.click("#more")
    page.click("#forget")
    page.wait_for_selector("#enter:not([hidden])")
    check("whoever is forgotten is out", page.request.get(address + "api/me").status == 401)
    chrome.close()
print("all good")
