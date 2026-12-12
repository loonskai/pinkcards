"""Reverso session handling + transports for the (private, unofficial) favourites endpoint.

Findings (Phase 0 probes, no login):
  * context.reverso.net sits behind Cloudflare: plain HTTP clients (curl/httpx) and *headless* Chrome get a
    `403 cf-mitigated: challenge` page; a *headed* real Chrome passes.
  * Playwright's `context.request` (outside the page) is challenged too; `fetch()` run INSIDE a headed page works.
  * Chrome is started as a plain process and Playwright attaches over CDP (see open_browser).
  * Endpoint: GET https://context.reverso.net/bst-web-user/user/favourites
        ?sourceLang=&targetLang=&start=&length=&order=10      (from `reverso-context-api`, page size 50)
    anonymous -> {"status":403,"message":"Forbidden access. Only allowed users."}

Cookie VALUES are never logged or printed.
"""
from __future__ import annotations

import json
import os
import time
from contextlib import contextmanager
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Callable, Iterator
from urllib.parse import urlparse

import httpx

from ..config import Settings

CONTEXT_HOST = "context.reverso.net"
TRANSLATION_URL = f"https://{CONTEXT_HOST}/translation/"
FAVOURITES_URL = f"https://{CONTEXT_HOST}/bst-web-user/user/favourites"
LOGIN_URL = "https://account.reverso.net/Account/Login?returnUrl=" + TRANSLATION_URL
PAGE_SIZE = 50
DEFAULT_UA = ("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) "
              "Chrome/130.0.0.0 Safari/537.36")
COOKIE_DOMAIN = ".reverso.net"
META_KEY = "_pinkcards"


class ReversoError(Exception):
    """Base class; messages are safe to show in the UI (no secrets)."""


class ReversoSetupError(ReversoError):
    """Chrome / Playwright is not usable."""


class ReversoNotConnected(ReversoError):
    """No session file."""


class ReversoLoginError(ReversoError):
    """Interactive sign-in did not complete."""


# ---------------------------------------------------------------- classification

@dataclass
class FavPage:
    status: int
    kind: str                 # ok | cloudflare | not_logged_in | error
    data: dict | None = None  # parsed JSON when kind == "ok"
    detail: str = ""          # short, secret-free description
    path: str = ""            # httpx | browser


def classify(status: int, content_type: str | None, cf_mitigated: str | None, body: str,
             path: str = "") -> FavPage:
    ct = (content_type or "").lower()
    if cf_mitigated or (status == 403 and "text/html" in ct and "just a moment" in body[:2000].lower()):
        return FavPage(status, "cloudflare", detail="Cloudflare challenge", path=path)
    data = None
    if "json" in ct or body.lstrip()[:1] in "{[":
        try:
            data = json.loads(body)
        except ValueError:
            data = None
    if status == 200 and isinstance(data, dict) and "results" in data:
        return FavPage(status, "ok", data=data, path=path)
    if status in (401, 403) or (isinstance(data, dict) and data.get("status") in (401, 403)):
        msg = data.get("message") if isinstance(data, dict) else ""
        return FavPage(status, "not_logged_in", detail=str(msg or f"HTTP {status}")[:200], path=path)
    if status in (301, 302, 303, 307, 308):
        return FavPage(status, "not_logged_in", detail="redirect (to login?)", path=path)
    return FavPage(status, "error", detail=f"HTTP {status}: {body[:200]!r}", path=path)


def favourites_params(start: int = 0, length: int = PAGE_SIZE, source_lang: str = "", target_lang: str = "") -> dict:
    return {"sourceLang": source_lang, "targetLang": target_lang, "start": start, "length": length, "order": 10}


# ---------------------------------------------------------------- session file

def session_path(settings: Settings) -> Path:
    return settings.path(settings.reverso.session_file)


def profile_path(settings: Settings) -> Path:
    return settings.path(settings.reverso.profile_dir)


def _write_session(settings: Settings, state: dict, source: str, user_agent: str | None) -> Path:
    state = {**state, META_KEY: {"source": source, "user_agent": user_agent,
                                 "saved_at": datetime.now(timezone.utc).isoformat(timespec="seconds")}}
    p = session_path(settings)
    p.parent.mkdir(parents=True, exist_ok=True)
    tmp = p.with_suffix(".tmp")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        json.dump(state, f)
    tmp.replace(p)
    return p


def parse_cookie_header(header: str) -> list[tuple[str, str]]:
    """'Cookie: a=b; c=d=e' -> [('a','b'), ('c','d=e')]. Raises ReversoError if nothing parseable."""
    h = header.strip()
    if h.lower().startswith("cookie:"):
        h = h[len("cookie:"):]
    pairs = []
    for part in h.replace("\r", "").replace("\n", " ").split(";"):
        name, sep, value = part.strip().partition("=")
        if sep and name.strip():
            pairs.append((name.strip(), value.strip()))
    if not pairs:
        raise ReversoError("no cookies found: paste the value of the 'Cookie' request header (name=value; name=value…)")
    return pairs


def save_pasted_cookie(settings: Settings, cookie_header: str, user_agent: str | None = None) -> Path:
    """Fallback: store a raw `Cookie:` header in the same (Playwright storage_state-compatible) shape.

    Pass the browser's User-Agent too if you can: Cloudflare's `cf_clearance` cookie is tied to it."""
    cookies = [{"name": n, "value": v, "domain": COOKIE_DOMAIN, "path": "/", "expires": -1,
                "httpOnly": False, "secure": True, "sameSite": "Lax"} for n, v in parse_cookie_header(cookie_header)]
    return _write_session(settings, {"cookies": cookies, "origins": []}, "pasted", user_agent)


@dataclass
class Session:
    cookies: httpx.Cookies
    user_agent: str | None
    source: str | None
    names: list[str]          # cookie NAMES only (safe to show)


def load_session(settings: Settings) -> Session:
    p = session_path(settings)
    if not p.exists():
        raise ReversoNotConnected("not connected")
    try:
        state = json.loads(p.read_text("utf-8"))
    except (OSError, ValueError) as e:
        raise ReversoNotConnected(f"session file unreadable: {e}") from e
    now = time.time()
    jar, names = httpx.Cookies(), []
    for c in state.get("cookies", []):
        dom = (c.get("domain") or "")
        if "reverso.net" not in dom:
            continue
        exp = c.get("expires", -1)
        if exp not in (None, -1) and exp > 0 and exp < now:
            continue  # expired
        jar.set(c["name"], c["value"], domain=dom, path=c.get("path") or "/")
        names.append(c["name"])
    if not names:
        raise ReversoNotConnected("session file has no usable reverso.net cookies")
    meta = state.get(META_KEY) or {}
    return Session(jar, meta.get("user_agent"), meta.get("source"), sorted(set(names)))


# ---------------------------------------------------------------- transport 1: httpx + cookies

def fetch_page_httpx(settings: Settings, start: int = 0, length: int = PAGE_SIZE, source_lang: str = "",
                     target_lang: str = "", client: httpx.Client | None = None) -> FavPage:
    s = load_session(settings)
    c = client or httpx.Client(timeout=30, follow_redirects=False)
    c.cookies = s.cookies
    r = c.get(FAVOURITES_URL, params=favourites_params(start, length, source_lang, target_lang),
              headers={"User-Agent": s.user_agent or DEFAULT_UA, "Accept": "application/json",
                       "Origin": f"https://{CONTEXT_HOST}", "Referer": TRANSLATION_URL,
                       "X-Requested-With": "XMLHttpRequest", "Accept-Language": "en-US,en;q=0.9"})
    return classify(r.status_code, r.headers.get("content-type"), r.headers.get("cf-mitigated"), r.text, "httpx")


# ---------------------------------------------------------------- transport 2: fetch() inside real Chrome

_FETCH_JS = """async (u) => {
  const r = await fetch(u, {credentials: 'include', redirect: 'manual',
      headers: {'X-Requested-With': 'XMLHttpRequest', 'Accept': 'application/json'}});
  return {status: r.status, type: r.type, ct: r.headers.get('content-type'),
          cf: r.headers.get('cf-mitigated'), body: await r.text()};
}"""


def browser_fetch(page, start: int = 0, length: int = PAGE_SIZE, source_lang: str = "",
                  target_lang: str = "") -> FavPage:
    """Call the favourites endpoint from inside a page that is on context.reverso.net (same origin)."""
    from urllib.parse import urlencode

    url = FAVOURITES_URL + "?" + urlencode(favourites_params(start, length, source_lang, target_lang))
    r = page.evaluate(_FETCH_JS, url)
    if r.get("type") == "opaqueredirect":
        return FavPage(302, "not_logged_in", detail="redirect (to login?)", path="browser")
    return classify(r["status"], r.get("ct"), r.get("cf"), r.get("body") or "", "browser")


def _pw_error():
    from playwright.sync_api import Error
    return Error


def find_chrome() -> str | None:
    import shutil
    import sys

    cands = {"darwin": ["/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"],
             "win32": [os.path.expandvars(r"%ProgramFiles%\\Google\\Chrome\\Application\\chrome.exe"),
                       os.path.expandvars(r"%ProgramFiles(x86)%\\Google\\Chrome\\Application\\chrome.exe"),
                       os.path.expandvars(r"%LocalAppData%\\Google\\Chrome\\Application\\chrome.exe")]
             }.get(sys.platform, [])
    for c in cands:
        if os.path.exists(c):
            return c
    return next((w for w in map(shutil.which, ("google-chrome", "google-chrome-stable", "chrome")) if w), None)


def _free_port() -> int:
    import socket

    with socket.socket() as sk:
        sk.bind(("127.0.0.1", 0))
        return sk.getsockname()[1]


@contextmanager
def open_browser(settings: Settings) -> Iterator:
    """The owner's installed Chrome, headed, with the dedicated persistent profile (data/reverso-profile).

    Chrome is started as an ORDINARY process (no Playwright launch flags, so no automation banner and
    navigator.webdriver is false) and Playwright only attaches to it over the DevTools port. This is what
    gives Google sign-in the best chance of not saying "this browser may not be secure" (unverified).
    The owner's everyday profile can't be used: Chrome >= 136 ignores remote debugging on the default
    profile directory. Headed is required: headless Chrome is challenged by Cloudflare.
    Never falls back to Playwright's bundled Chromium."""
    import json as _json
    import subprocess
    import urllib.request

    from playwright.sync_api import sync_playwright

    chrome = find_chrome()
    if not chrome:
        raise ReversoSetupError("Google Chrome is not installed. Install Chrome; the bundled Chromium is "
                                "deliberately not used.")
    prof = profile_path(settings)
    prof.mkdir(parents=True, exist_ok=True)
    port = _free_port()
    proc = subprocess.Popen(
        [chrome, f"--user-data-dir={prof}", f"--remote-debugging-port={port}", "--remote-debugging-address=127.0.0.1",
         "--no-first-run", "--no-default-browser-check", "about:blank"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        deadline = time.monotonic() + 20
        while True:
            if proc.poll() is not None:
                raise ReversoSetupError(
                    f"Chrome exited immediately; is the Reverso profile ({prof}) already open in another window?")
            try:
                _json.load(urllib.request.urlopen(f"http://127.0.0.1:{port}/json/version", timeout=1))
                break
            except OSError:
                if time.monotonic() > deadline:
                    raise ReversoSetupError("Chrome did not open its debugging port within 20 s") from None
                time.sleep(0.3)
        with sync_playwright() as p:
            try:
                browser = p.chromium.connect_over_cdp(f"http://127.0.0.1:{port}")
            except _pw_error() as e:
                raise ReversoSetupError(f"could not attach to Chrome: {str(e).splitlines()[0][:200]}") from e
            try:
                yield browser.contexts[0]
            finally:
                try:
                    browser.close()
                except _pw_error():
                    pass
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            proc.kill()


def pass_cloudflare(page, timeout_s: float = 30) -> None:
    """Open the context site and wait until Cloudflare's interstitial is gone."""
    page.goto(TRANSLATION_URL, wait_until="domcontentloaded")
    deadline = time.monotonic() + timeout_s
    while "just a moment" in (page.title() or "").lower():
        if time.monotonic() > deadline:
            raise ReversoError("Cloudflare challenge did not clear in the browser window")
        page.wait_for_timeout(1000)


def fetch_page_browser(settings: Settings, start: int = 0, length: int = PAGE_SIZE, source_lang: str = "",
                       target_lang: str = "", opener=open_browser) -> FavPage:
    with opener(settings) as ctx:
        page = ctx.pages[0] if ctx.pages else ctx.new_page()
        pass_cloudflare(page)
        return browser_fetch(page, start, length, source_lang, target_lang)


# ---------------------------------------------------------------- interactive sign-in

def _on_context_host(url: str) -> bool:
    return (urlparse(url).hostname or "") == CONTEXT_HOST


def connect_via_browser(settings: Settings, timeout_s: float = 300, poll_s: float = 3.0,
                        on_status: Callable[[str], None] | None = None, opener=open_browser) -> Path:
    """Open Chrome on Reverso's login page; the owner signs in (Google) by hand. Polls the favourites endpoint
    from inside the page (after Reverso redirects back to context.reverso.net) to detect a logged-in session,
    then saves the storage state to the session file. Raises ReversoLoginError on timeout/closed window."""
    say = on_status or (lambda s: None)
    PwError = _pw_error()
    with opener(settings) as ctx:
        page = ctx.pages[0] if ctx.pages else ctx.new_page()
        page.goto(LOGIN_URL, wait_until="domcontentloaded")
        say("waiting_for_login")
        deadline = time.monotonic() + timeout_s
        while True:
            if page.is_closed():
                raise ReversoLoginError("the browser window was closed before sign-in finished")
            if _on_context_host(page.url):
                try:
                    r = browser_fetch(page, 0, 1)
                except PwError:
                    r = None  # page navigating / closing; look again next tick
                if r is not None and r.kind == "ok":
                    break
            if time.monotonic() > deadline:
                raise ReversoLoginError(f"timed out after {int(timeout_s // 60)} minutes waiting for sign-in")
            try:
                page.wait_for_timeout(poll_s * 1000)
            except PwError:
                raise ReversoLoginError("the browser window was closed before sign-in finished") from None
        ua = page.evaluate("navigator.userAgent")
        path = _write_session(settings, ctx.storage_state(), "browser", ua)
    say("connected")
    return path
