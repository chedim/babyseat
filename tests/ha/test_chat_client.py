"""The client's chat calls (#1143): the seat's chat is one flat list (docs/messenger.md). `message` posts to `/membrane/chat/message` (the speaker as a first line) and
waits for the reactor's message `<id>-r<n>`; `prompt` only posts. No `/session` route is called. A fake seat on loopback."""
import importlib

import aiohttp
import pytest

from .fakeseat import FakeSeat


def _client(s, seat):
    return importlib.import_module("cc_membrane.seat_client").SeatClient(s, seat.url, "tok-good")


def test_a_message_goes_to_the_one_chat_with_the_speaker_line_and_the_reactors_answer_comes_back(ha, run):
    async def go():
        async with FakeSeat("tok-good") as seat, aiohttp.ClientSession() as s:
            answer = await _client(s, seat).message("is the door locked?", "Dima")
            return answer, [(m, p) for m, p, _h, _b in seat.seen], seat.messages
    answer, calls, rows = run(go())
    assert answer == "Done: [HA user: Dima]\nis the door locked?"
    assert ("POST", "/membrane/chat/message") in calls and not any(p.startswith("/session") for _m, p in calls)
    assert [r["sent_by"] for r in rows] == [None, "reactor"] and rows[1]["id"] == rows[0]["id"] + "-r1"


def test_prompt_only_posts_and_no_speaker_means_no_speaker_line(ha, run):
    async def go():
        async with FakeSeat("tok-good") as seat, aiohttp.ClientSession() as s:
            out = await _client(s, seat).prompt("the garage is open")
            return out, [(m, p) for m, p, _h, _b in seat.seen], seat.messages[0]["text"]
    out, calls, text = run(go())
    assert out is None and text == "the garage is open"
    assert calls == [("POST", "/membrane/chat/message")], "nothing waits for the answer"


def test_a_refused_post_is_a_seat_error(ha, run):
    async def go():
        async with FakeSeat("tok-good") as seat, aiohttp.ClientSession() as s:
            seat.status_override = 503
            with pytest.raises(importlib.import_module("cc_membrane.seat_client").SeatError):
                await _client(s, seat).message("hello")
    run(go())
