"""Compare standalone Luau 0.750 conformance scripts with VM builds."""
import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SUITE = ROOT / "target/luau-upstream/tests/conformance"
LUAU = ROOT / "tools/luau/luau.exe"
EXE = ROOT / "target/release/luau_obfuscator.exe"
CASES = """assert attrib basic bitwise buffers calls clear closure constructs coroutine
events explicit_type_instantiations ifelseexpr iflocal iter literals locals math
move pcall pm sort strconv stringinterp strings tables tpack types utf8 vararg
vector_library whilelocal""".split()


def run(*args):
    return subprocess.run(args, capture_output=True, timeout=30, cwd=ROOT)


def normalized(name, data):
    if name == "events":
        # Preserve equality between printed references within each process.
        refs = {}
        def label(match):
            return refs.setdefault(match[0], str(len(refs)).encode())
        return re.sub(rb"0x[0-9a-fA-F]+", label, data)
    if name == "sort":
        # The benchmark prints elapsed seconds and random comparison counts.
        return re.sub(rb"\d+\.\d+ sec\.|\d+ comparisons", b"<metric>", data)
    return data


def check(name, level):
    source = SUITE / (name + ".luau")
    output = ROOT / "target" / (name + level + ".conformance.luau")
    original = run(LUAU, level, source)
    if original.returncode:
        return "host", original.stderr
    build = run(EXE, source, output, "--vm", level, "--seed", "77")
    if build.returncode:
        return "build", build.stderr
    actual = run(LUAU, output)
    if actual.returncode:
        return "runtime", actual.stderr
    if normalized(name, original.stdout) != normalized(name, actual.stdout):
        return "output", actual.stdout
    return "pass", b""


if __name__ == "__main__":
    if not SUITE.is_dir():
        sys.exit("Missing target/luau-upstream/tests/conformance")
    counts = {}
    parser = argparse.ArgumentParser()
    parser.add_argument("-O", choices=["0", "1", "2"], default="0")
    parser.add_argument("cases", nargs="*")
    args = parser.parse_args()
    for case in args.cases or CASES:
        try:
            status, info = check(case, "-O" + args.O)
        except subprocess.TimeoutExpired:
            status, info = "timeout", b""
        counts[status] = counts.get(status, 0) + 1
        print(case, status, info[:130].decode(errors="replace").strip(), flush=True)
    print(counts)
    sys.exit(int(any(k != "pass" for k in counts)))
