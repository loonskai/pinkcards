import json

import httpx
import pytest

from app.sources import reverso_auth as ra
from app.sources.reverso_auth import (ReversoError, ReversoLoginError, ReversoNotConnected, classify,
                                      connect_via_browser, load_session, parse_cookie_header, save_pasted_cookie)


@pytest.fixture
def rsettings(settings, tmp_path):
    settings.reverso.session_file = str(tmp_path / "secrets" / "reverso_session.json")
    settings.reverso.profile_dir = str(tmp_path / "profile")
    return settings


def test_classify():
    assert classify(200, "application/json", None, '{"results": [], "numTotalResults": 0}').kind == "ok"
    assert classify(403, "text/html", "challenge", "<html>Just a moment...").kind == "cloudflare"
    assert classify(403, "text/html; charset=UTF-8", None, "<title>Just a moment...</title>").kind == "cloudflare"
    r = classify(403, "application/json", None, '{"status":403,"message":"Forbidden access. Only allowed users."}')
    assert r.kind == "not_logged_in" and "Only allowed" in r.detail
    assert classify(302, None, None, "").kind == "not_logged_in"
    assert classify(500, "text/plain", None, "boom").kind == "error"


def test_parse_cookie_header():
    assert parse_cookie_header("Cookie: a=b; c=d=e;  f=") == [("a", "b"), ("c", "d=e"), ("f", "")]
    assert parse_cookie_header("a=1;\nb=2") == [("a", "1"), ("b", "2")]
    with pytest.raises(ReversoError):
        parse_cookie_header("  garbage without equals ")


def test_pasted_cookie_roundtrip(rsettings):
    p = save_pasted_cookie(rsettings, "Cookie: cf_clearance=SECRET1; sid=SECRET2", user_agent="UA/1")
    assert oct(p.stat().st_mode & 0o777) == "0o600"
    state = json.loads(p.read_text())
    assert {c["name"] for c in state["cookies"]} == {"cf_clearance", "sid"}
    assert all(c["domain"] == ".reverso.net" for c in state["cookies"])
    s = load_session(rsettings)
    assert s.user_agent == "UA/1" and s.source == "pasted" and s.names == ["cf_clearance", "sid"]
    assert s.cookies.get("sid", domain=".reverso.net") == "SECRET2"
    assert "SECRET" not in repr(s.names)


def test_load_session_missing_and_expired(rsettings):
    with pytest.raises(ReversoNotConnected, match="not connected"):
        load_session(rsettings)
    p = ra.session_path(rsettings)
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(json.dumps({"cookies": [
        {"name": "old", "value": "x", "domain": ".reverso.net", "path": "/", "expires": 1},
        {"name": "other", "value": "x", "domain": ".example.com", "path": "/", "expires": -1}]}))
    with pytest.raises(ReversoNotConnected, match="no usable"):
        load_session(rsettings)


def test_httpx_transport_detects_cloudflare_and_ok(rsettings):
    save_pasted_cookie(rsettings, "sid=1")
    seen = {}

    def handler(req):
        seen["q"] = dict(req.url.params); seen["cookie"] = req.headers.get("cookie")
        if "block" in seen.get("mode", ""):
            return httpx.Response(403, headers={"cf-mitigated": "challenge", "content-type": "text/html"}, text="x")
        return httpx.Response(200, json={"results": [{"srcText": "bonjour"}], "numTotalResults": 1})

    c = httpx.Client(transport=httpx.MockTransport(handler))
    r = ra.fetch_page_httpx(rsettings, 0, 5, client=c)
    assert r.kind == "ok" and r.path == "httpx" and seen["q"]["length"] == "5" and "sid=1" in seen["cookie"]
    seen["mode"] = "block"
    assert ra.fetch_page_httpx(rsettings, client=c).kind == "cloudflare"


# ---- connect_via_browser with a fake page/context (no real browser) ----

class FakePage:
    def __init__(self, urls, results, closed_after=None):
        self.urls, self.results, self.i, self.closed_after = list(urls), list(results), 0, closed_after
        self.url = "about:blank"; self._closed = False
    def goto(self, url, **kw): self.url = url
    def is_closed(self): return self._closed
    def wait_for_timeout(self, ms):
        self.i += 1
        if self.closed_after is not None and self.i >= self.closed_after:
            self._closed = True
        self.url = self.urls[min(self.i, len(self.urls) - 1)]
    def evaluate(self, js, arg=None):
        if js == "navigator.userAgent":
            return "FakeUA"
        r = self.results[min(self.i, len(self.results) - 1)]
        return r


NOT_IN = {"status": 403, "type": "basic", "ct": "application/json", "cf": None,
          "body": '{"status":403,"message":"Forbidden access. Only allowed users."}'}
IN = {"status": 200, "type": "basic", "ct": "application/json", "cf": None,
      "body": '{"results": [], "numTotalResults": 0}'}


class FakeCtx:
    def __init__(self, page): self.pages = [page]
    def storage_state(self):
        return {"cookies": [{"name": "sid", "value": "V", "domain": ".reverso.net", "path": "/", "expires": -1}],
                "origins": []}


def _opener(page):
    from contextlib import contextmanager

    @contextmanager
    def opener(settings):
        yield FakeCtx(page)
    return opener


def test_connect_success_saves_session_and_reports_states(rsettings):
    ctx_url = "https://context.reverso.net/translation/"
    page = FakePage(urls=["https://accounts.google.com/x", "https://accounts.google.com/y", ctx_url, ctx_url],
                    results=[NOT_IN, NOT_IN, NOT_IN, IN])
    states = []
    path = connect_via_browser(rsettings, timeout_s=60, poll_s=0.001, on_status=states.append, opener=_opener(page))
    assert states == ["waiting_for_login", "connected"]
    s = load_session(rsettings)
    assert s.source == "browser" and s.user_agent == "FakeUA" and path.exists()


def test_connect_timeout_and_closed(rsettings):
    page = FakePage(urls=["https://context.reverso.net/translation/"], results=[NOT_IN])
    with pytest.raises(ReversoLoginError, match="timed out"):
        connect_via_browser(rsettings, timeout_s=0.01, poll_s=0.01, opener=_opener(page))
    assert not ra.session_path(rsettings).exists()
    page = FakePage(urls=["https://accounts.google.com/x"], results=[NOT_IN], closed_after=2)
    with pytest.raises(ReversoLoginError, match="closed"):
        connect_via_browser(rsettings, timeout_s=60, poll_s=0.001, opener=_opener(page))


def test_no_cookie_values_in_errors(rsettings):
    save_pasted_cookie(rsettings, "sid=TOPSECRET")
    c = httpx.Client(transport=httpx.MockTransport(lambda r: httpx.Response(500, text="oops")))
    assert "TOPSECRET" not in ra.fetch_page_httpx(rsettings, client=c).detail


def test_open_browser_without_chrome(rsettings, monkeypatch):
    monkeypatch.setattr(ra, "find_chrome", lambda: None)
    with pytest.raises(ra.ReversoSetupError, match="not installed"):
        with ra.open_browser(rsettings):
            pass
