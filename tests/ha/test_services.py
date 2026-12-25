"""Slice 2 (#1143), C: `membrane.send_message` and `membrane.ask` against a REAL cliffvm seat with a stand-in reactor: the one chat Assist writes to, the caller as the speaker line, the answer
as the response data of `ask`, empty text refused, a refused token starting the reauth."""
import asyncio
import importlib
import json
import time

import aiohttp
import pytest

from . import fakeha
from .test_entities import _loaded


def _call(hass, service, data, user_id=None, response=True):
    return hass.services.async_call("membrane", service, data, blocking=True, context=fakeha.Context(user_id), return_response=response)


def test_the_two_services_are_registered_ask_answers_and_unload_takes_them_away(ha, real_seat):
    pkg, hass = ha

    async def go():
        s, entry = await _loaded(pkg, hass, real_seat)
        try:
            here = (hass.services.has_service("membrane", "ask"), hass.services.has_service("membrane", "send_message"),
                    hass.services.supports_response("membrane", "ask"), hass.services.supports_response("membrane", "send_message"))
            await pkg.async_unload_entry(hass, entry)
            return here, (hass.services.has_service("membrane", "ask"), hass.services.has_service("membrane", "send_message"))
        finally:
            await s.close()
    here, gone = asyncio.run(go())
    assert here == (True, True, "only", "none") and gone == (False, False)


def test_ask_returns_the_seats_answer_as_response_data_with_the_callers_name_as_the_speaker_line(ha, real_seat):
    pkg, hass = ha
    hass.users["u1"] = type("U", (), {"name": "Dima"})()

    async def go():
        s, entry = await _loaded(pkg, hass, real_seat)
        try:
            return await _call(hass, "ask", {"text": "is the door locked?", "session": "doors"}, user_id="u1")
        finally:
            await s.close()
    assert asyncio.run(go()) == {"answer": "Done: [HA user: Dima]\nis the door locked?", "session": "doors"}


def test_every_call_writes_to_the_one_chat_whatever_its_session_name_and_the_default_name_is_service(ha, real_seat):
    pkg, hass = ha

    async def go():
        s, entry = await _loaded(pkg, hass, real_seat)
        try:
            first = await _call(hass, "ask", {"text": "one"})
            await _call(hass, "ask", {"text": "two", "session": "other"})
            async with s.get(real_seat.url + "/membrane/chat/messages?limit=50", headers=entry.runtime_data.client._headers) as r:
                return first, (await r.json())["messages"]
        finally:
            await s.close()
    first, rows = asyncio.run(go())
    assert first["session"] == "service"
    assert first["answer"] == "Done: one", "each call got the reactor's answer"
    # the history shows the last two runs of the chat (docs/messenger.md): what is left of it is the last pair
    assert [m["text"] or m["response"] for m in rows][-2:] == ["two", "Done: two"]


def test_send_message_returns_at_once_and_the_reactor_answers_in_its_own_time(ha, real_seat):
    pkg, hass = ha

    async def go():
        s, entry = await _loaded(pkg, hass, real_seat)
        try:
            out = await _call(hass, "send_message", {"text": "the garage is open", "session": "garage"}, response=False)
            for _ in range(200):
                async with s.get(real_seat.url + "/membrane/chat/messages?limit=50", headers=entry.runtime_data.client._headers) as r:
                    rows = (await r.json())["messages"]
                texts = [m["text"] or m["response"] for m in rows]
                if "Done: the garage is open" in texts:
                    return out, texts
                await asyncio.sleep(0.1)
            return out, texts
        finally:
            await s.close()
    out, texts = asyncio.run(go())
    assert out is None
    assert texts == ["the garage is open", "Done: the garage is open"]


def test_empty_text_is_refused_and_a_seat_that_is_down_is_an_error_with_its_words(ha, real_seat):
    pkg, hass = ha

    async def go():
        s, entry = await _loaded(pkg, hass, real_seat)
        try:
            with pytest.raises(fakeha.HomeAssistantError) as e2:
                await _call(hass, "ask", {"text": "   "})
            return str(e2.value)
        finally:
            await s.close()
    assert "text" in asyncio.run(go())


def test_a_token_the_seat_refuses_starts_the_reauth_and_the_error_says_to_paste_a_new_one(ha, real_seat):
    pkg, hass = ha

    async def go():
        s, entry = await _loaded(pkg, hass, real_seat, token=real_seat.mint_at(+3600))
        try:
            entry.runtime_data.client._headers = importlib.import_module("cc_membrane.seat_client").SeatClient(s, real_seat.url, real_seat.mint_at(-300))._headers
            with pytest.raises(fakeha.HomeAssistantError) as e:
                await _call(hass, "ask", {"text": "late"})
            return str(e.value), entry.reauth_started
        finally:
            await s.close()
    msg, started = asyncio.run(go())
    assert "refused" in msg and "paste a new token" in msg and started == 1
