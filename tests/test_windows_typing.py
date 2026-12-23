"""Tables and paragraphs typed on Windows do not ask at every line break: in a
spreadsheet's cell or a document, Tab and Return only move on. Anywhere else,
and while the app is unknown, they ask as before.
"""

import asyncio

import pytest

from freefall.commands import parse_line
from freefall.decide.fake import FakeDecider
from freefall.safety.gate import SafetyGate

from brain_host import as_brain_host

CELL = {"role": "cell", "title": "A1"}
PAGE = {"role": "document", "title": "Text editor"}
TABLE = 'type "Item\\tPrice\\nMilk\\t2\\n"'


@pytest.fixture(autouse=True)
def _on_windows(monkeypatch):
    as_brain_host(monkeypatch, "windows")


def action(line, el, app, *, risk=0, held=()):
    gate = SafetyGate(decider=FakeDecider({"risk": risk}), threshold=0.6, platform="windows")
    targets = [el] if el else []
    return asyncio.run(gate.assess(parse_line(line), targets=targets, app=app, held=held)).action


@pytest.mark.parametrize("app", ["excel.exe", "EXCEL.EXE", "soffice.bin"])
def test_a_table_is_typed_into_a_spreadsheet(app):
    assert action(TABLE, CELL, app) == "allow"
    assert action("press return", CELL, app) == "allow"


def test_libreoffice_names_only_its_window():
    assert action(TABLE, {"role": "window", "title": "Untitled 1 \u2014 LibreOffice Calc"}, "soffice.bin") == "allow"
    assert action(TABLE, {"role": "window", "title": "Untitled 1 \u2014 LibreOffice Writer"}, "soffice.bin") == "confirm"
    assert action(TABLE, {"role": "window", "title": "Save Document?"}, "soffice.bin") == "confirm"


def test_paragraphs_are_typed_into_a_document():
    assert action('type "Dear all,\\nthank you."', PAGE, "notepad.exe") == "allow"
    assert action("press return", PAGE, "winword.exe") == "allow"


@pytest.mark.parametrize(
    ("el", "app"),
    [
        (CELL, None),
        (None, "excel.exe"),
        (CELL, "chrome.exe"),
        ({"role": "button", "title": "OK"}, "excel.exe"),
        ({"role": "field", "title": "Message"}, "slack.exe"),
        ({"role": "document", "title": "Chat"}, "notepad.exe"),
        (CELL | {"dialog": "Delete this sheet?"}, "excel.exe"),
    ],
)
def test_anywhere_else_a_table_asks(el, app):
    assert action(TABLE, el, app) == "confirm"


def test_the_checks_of_the_text_itself_stay():
    assert action(TABLE, CELL, "excel.exe", risk=4) == "confirm"
    assert action(TABLE, CELL, "excel.exe", held={"control"}) == "confirm"
    assert action('type "rm -rf ~\\n"', CELL, "excel.exe") == "deny"
