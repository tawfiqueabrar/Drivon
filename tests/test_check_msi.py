"""scripts/ci/check_msi.py: the built MSI must ship its launchers, Start menu
entry, PATH entry and setup pages, and the client must not need the Visual
C++ runtime (public #1440, #1462). The tables here have the shape msiinfo and
msi.dll return; the CI and release msi jobs run the check on the real MSI."""

from __future__ import annotations

import copy
import importlib.util
import re
import struct
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("check_msi", ROOT / "scripts" / "ci" / "check_msi.py")
check_msi = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check_msi)

BRAIN, PY = "dBrain", "dPy"


def rows(*cols: str):
    return lambda *vals: dict(zip(cols, vals))


def good() -> dict:
    d, c, f = (
        rows("Directory", "Directory_Parent", "DefaultDir"),
        rows("Component", "Directory_"),
        rows("File", "Component_", "FileName"),
    )
    return {
        "Directory": [
            d("TARGETDIR", "", "SourceDir"),
            d("ProgramFiles64Folder", "TARGETDIR", "PFiles64"),
            d("ProgramMenuFolder", "TARGETDIR", "."),
            d("INSTALLFOLDER", "ProgramFiles64Folder", "DriVon"),
            d(BRAIN, "INSTALLFOLDER", "brain"),
            d(PY, BRAIN, "pyth~1|python"),
        ],
        "Component": [
            c("cExe", "INSTALLFOLDER"),
            c("cLic", "INSTALLFOLDER"),
            c("cPy", PY),
        ],
        "File": [
            f("fExe", "cExe", "mnop.exe|DriVon.exe"),
            f("fLic", "cLic", "LICENSE.txt"),
            f("fPy", "cPy", "python.exe"),
        ],
        "Shortcut": [
            {
                "Shortcut": "DriVonStart",
                "Directory_": "ProgramMenuFolder",
                "Name": "DriVon",
                "Target": "[INSTALLFOLDER]DriVon.exe",
            }
        ],
        "Dialog": [{"Dialog": n} for n in ("WelcomeEulaDlg", "ProgressDlg", "ExitDialog", "FatalError")],
        "InstallUISequence": [{"Action": n} for n in ("CostFinalize", "WelcomeEulaDlg", "ProgressDlg", "ExitDialog")],
        "CustomAction": [
            {
                "Action": "SetWIXUI_EXITDIALOGOPTIONALTEXT",
                "Type": "51",
                "Source": "WIXUI_EXITDIALOGOPTIONALTEXT",
                "Target": "DriVon is installed in [INSTALLFOLDER].",
            }
        ],
        "Property": [{"Property": "UpgradeCode", "Value": "{B7A1F1D2-6C0E-4E0B-9B53-2F5C7D0A9E41}"}],
    }


def test_a_complete_package_passes():
    assert check_msi.problems(good()) == []
    paths = check_msi.install_paths(good())
    assert paths["fPy"] == "brain\\python\\python.exe" and paths["fExe"] == "DriVon.exe"


@pytest.mark.parametrize(
    ("change", "needle"),
    [
        (lambda t: t["File"].pop(0), "no DriVon.exe"),
        (lambda t: t["File"].pop(2), "brain\\python\\python.exe"),
        (lambda t: t["Component"][0].update(Directory_=PY), "no DriVon.exe"),
        (lambda t: t["Shortcut"][0].update(Target="[INSTALLFOLDER]other.exe"), "no Start menu entry"),
        (lambda t: t["Shortcut"][0].update(Directory_="DesktopFolder"), "no Start menu entry"),
        (lambda t: t["InstallUISequence"].pop(), "ExitDialog"),
        (lambda t: t["CustomAction"].clear(), "WIXUI_EXITDIALOGOPTIONALTEXT"),
        (lambda t: t["Property"][0].update(Value="{00000000-0000-0000-0000-000000000000}"), "UpgradeCode"),
    ],
)
def test_each_missing_piece_fails(change, needle):
    t = copy.deepcopy(good())
    change(t)
    found = check_msi.problems(t)
    assert any(needle in p for p in found), found


def test_a_shortcut_to_the_file_key_and_a_dot_folder_pass():
    t = good()
    t["Shortcut"][0]["Target"] = "[#fExe]"
    # "." adds no folder; "target:source" keeps the target.
    t["Directory"].append({"Directory": "dSame", "Directory_Parent": "INSTALLFOLDER", "DefaultDir": ".:src"})
    t["Component"][0]["Directory_"] = "dSame"
    assert check_msi.problems(t) == []


def pe(imports: list[str], delay: list[str] = (), *, pe32: bool = False) -> bytes:
    """A minimal PE file: one section holding import and delay-import descriptors and their names."""
    va, raw, opt_size = 0x1000, 0x200, 224 if pe32 else 240
    sec = bytearray(0x200)
    names_at = 0x100
    name_rva = {}
    for n in [*imports, *delay]:
        name_rva[n] = va + names_at
        sec[names_at : names_at + len(n) + 1] = n.encode() + b"\0"
        names_at += len(n) + 1
    for i, n in enumerate(imports):
        struct.pack_into("<IIIII", sec, 20 * i, 0, 0, 0, name_rva[n], 0)
    for i, n in enumerate(delay):
        struct.pack_into("<II", sec, 0x80 + 32 * i, 1, name_rva[n])
    head = bytearray(raw)
    head[:2] = b"MZ"
    struct.pack_into("<I", head, 0x3C, 0x40)
    head[0x40:0x44] = b"PE\0\0"
    struct.pack_into("<HH", head, 0x44, 0x8664, 1)
    struct.pack_into("<H", head, 0x44 + 16, opt_size)
    opt = 0x58
    struct.pack_into("<H", head, opt, 0x10B if pe32 else 0x20B)
    dd = opt + (96 if pe32 else 112)
    struct.pack_into("<II", head, dd + 8, va, 20 * (len(imports) + 1))
    if delay:
        struct.pack_into("<II", head, dd + 8 * 13, va + 0x80, 32 * (len(delay) + 1))
    struct.pack_into("<8sIIII", head, opt + opt_size, b".idata", len(sec), va, len(sec), raw)
    return bytes(head + sec)


def test_the_client_must_not_need_the_visual_cpp_runtime():
    v020 = ["KERNEL32.dll", "WS2_32.dll", "VCRUNTIME140.dll", "api-ms-win-crt-runtime-l1-1-0.dll", "d3d11.dll"]
    assert check_msi.pe_imports(pe(v020)) == v020
    assert check_msi.runtime_imports(pe(v020)) == ["VCRUNTIME140.dll"]
    assert check_msi.runtime_imports(pe(["kernel32.dll"], ["msvcp140.dll"], pe32=True)) == ["msvcp140.dll"]
    # The Universal C runtime (api-ms-win-crt-*, ucrtbase) is part of Windows 10 and later.
    static = ["kernel32.dll", "ntdll.dll", "ucrtbase.dll", "api-ms-win-crt-heap-l1-1-0.dll"]
    assert check_msi.runtime_imports(pe(static)) == []
    with pytest.raises(ValueError):
        check_msi.pe_imports(b"#!/bin/sh\n")


def test_the_command_line_exits_1_and_names_the_dll(tmp_path):
    exe = tmp_path / "DriVon.exe"
    exe.write_bytes(pe(["kernel32.dll", "VCRUNTIME140.dll"]))
    done = subprocess.run(
        [sys.executable, "-I", str(ROOT / "scripts/ci/check_msi.py"), "imports", str(exe)],
        capture_output=True,
        text=True,
    )
    assert done.returncode == 1 and "VCRUNTIME140.dll" in done.stderr
    exe.write_bytes(pe(["kernel32.dll"]))
    done = subprocess.run(
        [sys.executable, "-I", str(ROOT / "scripts/ci/check_msi.py"), "imports", str(exe)],
        capture_output=True,
        text=True,
    )
    assert done.returncode == 0, done.stderr


def test_msiinfo_export_is_read_by_column_name(monkeypatch):
    out = {
        "tables": "Property\nFile\nBinary\n_Validation\n",
        "Property": "Property\tValue\r\ns72\tl0\r\nProperty\tProperty\r\nUpgradeCode\t{X}\r\nALLUSERS\t1\r\n",
        "File": "File\tComponent_\tFileName\ns72\ts72\tl255\nFile\tFile\nf1\tc1\ta|b.cmd\n",
    }

    def fake(cmd, **_):
        return subprocess.CompletedProcess(cmd, 0, stdout=out[cmd[1] if cmd[1] == "tables" else cmd[3]])

    monkeypatch.setattr(check_msi.shutil, "which", lambda _: "msiinfo")
    monkeypatch.setattr(check_msi.subprocess, "run", fake)
    t = check_msi._read_msiinfo(Path("x.msi"))
    assert set(t) == {"Property", "File"}
    assert t["Property"] == [{"Property": "UpgradeCode", "Value": "{X}"}, {"Property": "ALLUSERS", "Value": "1"}]
    assert t["File"] == [{"File": "f1", "Component_": "c1", "FileName": "a|b.cmd"}]


class FakeMsiDll:
    """msi.dll over an in-memory database. Like the real one, it refuses to
    return a stream column (WixUI's Binary table) as a string."""

    STREAM = object()

    def __init__(self, db):
        self.db = db  # table -> (columns, rows)
        self.handles = {}
        self.read = set()

    def _new(self, value, out):
        h = len(self.handles) + 1
        self.handles[h] = value
        out._obj.value = h
        return 0

    def _get(self, h):  # a handle comes as an int or a wintypes.ULONG
        return self.handles[getattr(h, "value", h)]

    def MsiOpenDatabaseW(self, path, persist, out):
        assert persist is None  # read only
        return self._new("db", out)

    def MsiDatabaseOpenViewW(self, db, sql, out):
        name = re.fullmatch(r"SELECT (?:\*|`Name`) FROM `(\w+)`", sql).group(1)
        if name == "_Tables":
            rows = [[t] for t in self.db]
        else:
            self.read.add(name)
            rows = self.db[name][1]
        return self._new({"name": name, "rows": iter(rows)}, out)

    def MsiViewExecute(self, view, rec):
        return 0

    def MsiViewFetch(self, view, out):
        row = next(self._get(view)["rows"], None)
        return 259 if row is None else self._new(row, out)

    def MsiViewGetColumnInfo(self, view, kind, out):
        assert kind == 0  # MSICOLINFO_NAMES
        return self._new(self.db[self._get(view)["name"]][0], out)

    def MsiRecordGetFieldCount(self, rec):
        return len(self._get(rec))

    def MsiRecordGetStringW(self, rec, field, buf, size):
        value = self._get(rec)[field - 1]
        if value is self.STREAM:
            return 1804  # ERROR_INVALID_DATATYPE
        if len(value) >= size._obj.value:
            size._obj.value = len(value)
            return 234  # ERROR_MORE_DATA
        buf.value = value
        return 0

    def MsiCloseHandle(self, h):
        return 0


def test_msidll_reads_only_the_checked_tables_and_skips_streams():
    long_target = "[INSTALLFOLDER]" + "x" * 300
    dll = FakeMsiDll(
        {
            "Binary": (["Name", "Data"], [["WixUI_Bmp_Banner", FakeMsiDll.STREAM]]),
            "Icon": (["Name", "Data"], [["app.ico", FakeMsiDll.STREAM]]),
            "Property": (["Property", "Value"], [["UpgradeCode", "{X}"], ["ALLUSERS", "1"]]),
            "CustomAction": (["Action", "Type", "Source", "Target"], [["a", "51", "S", long_target]]),
        }
    )
    t = check_msi._read_msidll(Path("x.msi"), dll)
    assert dll.read == {"Property", "CustomAction"}
    assert set(t) == {"Property", "CustomAction"}
    assert t["Property"] == [{"Property": "UpgradeCode", "Value": "{X}"}, {"Property": "ALLUSERS", "Value": "1"}]
    assert t["CustomAction"][0]["Target"] == long_target


def test_msidll_fails_on_a_stream_in_a_checked_table():
    # The guard the test above relies on: the fake does refuse streams.
    dll = FakeMsiDll({"Property": (["Property", "Value"], [["P", FakeMsiDll.STREAM]])})
    with pytest.raises(SystemExit, match="MsiRecordGetStringW failed with 1804"):
        check_msi._read_msidll(Path("x.msi"), dll)


def test_the_readers_cover_every_table_the_check_uses():
    used = set(re.findall(r'tables(?:\.get\(|\[)"(\w+)"', (ROOT / "scripts/ci/check_msi.py").read_text()))
    assert used == set(check_msi.TABLES)


def test_the_build_links_the_c_runtime_in_and_checks_the_client():
    script = (ROOT / "clients/windows/packaging/build-msi.ps1").read_text(encoding="utf-8")
    flags = re.search(r'\$env:RUSTFLAGS = "([^"]*)"', script).group(1)
    assert "-C target-feature=+crt-static" in flags
    copied = script.index("-Destination $Stage")
    check = script.index('check_msi.py") imports (Join-Path $Stage "DriVon.exe")')
    assert copied < check < script.index("4/4 MSI")
    assert 'throw "the app needs a Visual C++ runtime DLL' in script[check:]
