"""The one client of the seat (#1143): an aiohttp session, one auth header, the three calls Assist makes. No Home Assistant import, so
it runs against a real seat in the tests. A seat's door wants a token on every route (docs/auth.md): `Authorization: Basic
<user>:<token>`, the token being the password."""
from __future__ import annotations

import asyncio
import base64

import aiohttp

from .const import (DEFAULT_SERVE_USER, HEALTH_TIMEOUT_S, ANSWER_POLL_S, SESSION_TIMEOUT_S, TURN_TIMEOUT_S)


class SeatError(Exception):
    """The seat could not do it; `str(e)` is the cause, in the seat's own words where it gave some."""


class SeatAuthError(SeatError):
    """The door answered 401: the token is wrong, signed by another key, or past its life."""


class SeatUnreachable(SeatError):
    """Nothing answered (refused, timed out, not HTTP)."""


def speaker_line(name: str) -> str:
    """Who is talking, as the first line of the message: `[HA user: X]` (the line the released proxy sent)."""
    clean = " ".join(str(name or "").split()).replace("]", ")")
    return f"[HA user: {clean}]"


def message_text(text: str, speaker: str) -> str:
    """The text of a message sent for a Home Assistant user: `[HA user: X]` as its first line, then the text."""
    return f"{speaker_line(speaker)}\n{text}" if speaker else text


class SeatClient:
    def __init__(self, session: aiohttp.ClientSession, url: str, token: str, user: str = DEFAULT_SERVE_USER) -> None:
        self._s = session
        self.url = str(url or "").strip().rstrip("/")
        self._user = user or DEFAULT_SERVE_USER
        self.set_token(token)

    def set_token(self, token: str) -> None:
        """The token every call sends from now on (a seat run inside Home Assistant hands its client a fresh one now and then)."""
        self._headers = {"Authorization": "Basic " + base64.b64encode(f"{self._user}:{token or ''}".encode()).decode()}

    async def _call(self, method: str, path: str, timeout: float, json=None):
        """-> (status, parsed body or None). 401 raises SeatAuthError; a failure to talk raises SeatUnreachable."""
        try:
            async with self._s.request(method, self.url + path, json=json, headers=self._headers,
                                       timeout=aiohttp.ClientTimeout(total=timeout)) as r:
                body = await r.json(content_type=None) if r.status != 204 else None
                status = r.status
        except SeatError:
            raise
        except Exception as e:                       # noqa: BLE001 (refused, timeout, a body that is not JSON)
            raise SeatUnreachable(f"{type(e).__name__}: {e}" if str(e) else type(e).__name__) from e
        if status == 401:
            raise SeatAuthError("the seat refused the token (wrong, or past its life)")
        return status, body

    async def health(self) -> dict:
        status, body = await self._call("GET", "/global/health", HEALTH_TIMEOUT_S)
        if status != 200:
            raise SeatError(f"/global/health answered {status}")
        return body or {}

    async def send(self, text: str, speaker: str = "") -> str:
        """One message into the seat's one chat (`POST /membrane/chat/message`); its id. Nothing answers it here: the seat's reactor does, by writing a message."""
        status, body = await self._call("POST", "/membrane/chat/message", SESSION_TIMEOUT_S, {"text": message_text(text, speaker)})
        if status not in (200, 202) or not isinstance(body, dict) or not body.get("id"):
            cause = body.get("error") if isinstance(body, dict) else None
            raise SeatError(f"the message answered {status}" + (f": {cause}" if isinstance(cause, str) else ""))
        return str(body["id"])

    async def message(self, text: str, speaker: str = "") -> str:
        """Send, then wait for the reactor's answer: the first message of the flat history that the reactor sent and that comes after ours (its `at` is later; the reactor's
        message carries its own id, `<ms>-r<n>`, not ours); its text. The wait is `TURN_TIMEOUT_S`."""
        mid = await self.send(text, speaker)
        loop = asyncio.get_event_loop()
        end = loop.time() + TURN_TIMEOUT_S
        while True:
            status, body = await self._call("GET", "/membrane/chat/messages?limit=50", SESSION_TIMEOUT_S)
            if status == 200 and isinstance(body, dict):
                rows = [m for m in body.get("messages") or [] if isinstance(m, dict)]
                ours = next((m for m in rows if m.get("id") == mid), None)
                if ours is not None:
                    for m in rows:
                        if m.get("sent_by") == "reactor" and float(m.get("at") or 0) >= float(ours.get("at") or 0):
                            return str(m.get("response") or m.get("text") or "").strip()
            if loop.time() >= end:
                raise SeatError("the seat did not answer in time")
            await asyncio.sleep(ANSWER_POLL_S)

    # ---- the seat's use of Home Assistant (slice 2; the routes of membrane/packs/ha.c1f; any verified token is the admin) ----------------------------------------------------

    async def calls(self) -> list:
        """The pending calls the model wrote: [{id, request}]."""
        status, body = await self._call("GET", "/membrane/ha/calls", HEALTH_TIMEOUT_S)
        if status != 200 or not isinstance(body, dict):
            raise SeatError(f"/membrane/ha/calls answered {status}")
        return [c for c in body.get("calls") or [] if isinstance(c, dict) and c.get("id")]

    async def claim(self, call_id: str) -> bool:
        """Take a call (the seat marks it running). False when it is not pending any more (another claim, or the seat gave it up)."""
        status, _ = await self._call("POST", "/membrane/ha/calls", HEALTH_TIMEOUT_S, {"id": call_id, "claim": True})
        if status in (404, 409):
            return False
        if status != 200:
            raise SeatError(f"claiming {call_id} answered {status}")
        return True

    async def finish(self, call_id: str, result: dict) -> None:
        """Answer a claimed call: {ok, response?, error?}."""
        status, body = await self._call("POST", "/membrane/ha/calls", HEALTH_TIMEOUT_S, {"id": call_id, "result": result})
        if status != 200:
            raise SeatError(f"answering {call_id} answered {status}: {body}")

    async def push_catalog(self, catalog: dict) -> None:
        status, body = await self._call("POST", "/membrane/ha/catalog", TURN_TIMEOUT_S, catalog)
        if status != 200:
            raise SeatError(f"the catalog answered {status}: {body}")

    async def metrics(self) -> list:
        """The seat's rows for Home Assistant's sensors ([] from a seat that has no `ha` pack)."""
        status, body = await self._call("GET", "/membrane/ha/metrics", HEALTH_TIMEOUT_S)
        return list((body or {}).get("rows") or []) if status == 200 and isinstance(body, dict) else []

    async def options(self) -> dict:
        status, body = await self._call("GET", "/membrane/options", HEALTH_TIMEOUT_S)
        return body if status == 200 and isinstance(body, dict) else {}

    async def set_model(self, model: str) -> None:
        """The seat's model, through the options route (the page's own post: {loops: <model>})."""
        status, body = await self._call("POST", "/membrane/options", HEALTH_TIMEOUT_S, {"loops": model})
        if status != 200:
            cause = (body or {}).get("error") if isinstance(body, dict) else None
            raise SeatError(f"the seat refused the model {model}: {cause if isinstance(cause, str) else status}")

    async def write_entity(self, spec: str, prop: str, value) -> str:
        """One `entity_write` on the seat's tool route (`POST /mcp`, what the model's own tools call; any verified token is the admin) -> the reply text."""
        body = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "entity_write", "arguments": {"spec": spec, "prop": prop, "value": value}}}
        status, got = await self._call("POST", "/mcp", HEALTH_TIMEOUT_S, body)
        res = (got or {}).get("result") if isinstance(got, dict) else None
        text = str((((res or {}).get("content") or [{}])[0] or {}).get("text") or "")
        if status != 200 or not isinstance(res, dict) or res.get("isError"):
            raise SeatError(f"writing {spec}.{prop} answered {status}: {text or got}")
        return text

    async def prompt(self, text: str, speaker: str = "") -> None:
        """A message the seat answers in its own time (nothing waits for the answer)."""
        await self.send(text, speaker)
