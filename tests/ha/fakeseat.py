"""A fake seat on 127.0.0.1 for the component's tests: the routes the component calls, with the door's own 401 (the same words and
header cliffvm sends) for a token it does not hold. The chat is the flat messenger (docs/messenger.md): a message is answered at once by a reactor message of its own id (`<ms>-r<n>`) that comes after it. Only ever listens on loopback."""
from __future__ import annotations

import base64

from aiohttp import web

BODY = web.RequestKey("body", object)
UNAUTH = {"error": {"message": "missing or invalid token", "type": "unauthorized"}}


class FakeSeat:
    def __init__(self, token="tok-good"):
        self.token = token
        self.seen: list[tuple[str, str, dict, object]] = []     # (method, path, headers, json body)
        self.messages: list[dict] = []                           # the flat chat: the person's messages and the reactor's
        self.status_override: int | None = None                  # an answer for every route (a seat that is down: 503)
        self.reply = lambda text: f"Done: {text}"

    def _pw(self, req):
        h = req.headers.get("Authorization", "")
        if h.startswith("Basic "):
            return base64.b64decode(h[6:]).decode().partition(":")[2]
        if h.startswith("Bearer "):
            return h[7:]
        return None

    @web.middleware
    async def _gate(self, req, handler):
        body = None
        if req.can_read_body:
            try:
                body = await req.json()
            except Exception:                          # noqa: BLE001
                body = None
        self.seen.append((req.method, req.path, dict(req.headers), body))
        req[BODY] = body
        if self.status_override:
            return web.json_response({"error": "down"}, status=self.status_override)
        if self._pw(req) != self.token:
            return web.json_response(UNAUTH, status=401, headers={"WWW-Authenticate": 'Bearer realm="membrane"'})
        return await handler(req)

    async def _health(self, req):
        return web.json_response({"healthy": True, "version": "9.9"})

    async def _send(self, req):
        text = (req[BODY] or {}).get("text") or ""
        mid = f"{1000 + len(self.messages):013d}-00000001"
        at = 1000.0 + len(self.messages)
        self.messages.append({"id": mid, "text": text, "response": None, "sent_by": None, "delivered": True, "at": at})
        self.messages.append({"id": f"{int(at * 1000) + 7}-rone", "text": "", "response": self.reply(text), "sent_by": "reactor", "delivered": True, "at": at + 0.007})
        return web.json_response({"id": mid})

    async def _history(self, req):
        n = int(req.query.get("limit") or 50)
        return web.json_response({"messages": self.messages[-n:], "more": False, "next": None})

    async def __aenter__(self):
        app = web.Application(middlewares=[self._gate])
        app.router.add_get("/global/health", self._health)
        app.router.add_post("/membrane/chat/message", self._send)
        app.router.add_get("/membrane/chat/messages", self._history)
        self._runner = web.AppRunner(app)
        await self._runner.setup()
        site = web.TCPSite(self._runner, "127.0.0.1", 0)
        await site.start()
        self.port = self._runner.addresses[0][1]
        self.url = f"http://127.0.0.1:{self.port}"
        return self

    async def __aexit__(self, *a):
        await self._runner.cleanup()
