"""Run the 11 host-dependent scripts with the Luau 0.750 C++ test runner."""
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
RUNNER = ROOT / "target/native-build/Luau.Conformance.exe"
SUITE = ROOT / "target/native-suite/tests/conformance"
EXE = ROOT / "target/release/luau_obfuscator.exe"
CASES = dict(zip(
    "basic buffers closure coroutine iter pcall pm tables types vararg vector_library".split(),
    "Basic Buffers Closure Coroutine Iter PCall PatternMatch Tables Types VarArg VectorLibrary".split(),
    strict=True,
))


def run(case):
    result = subprocess.run([RUNNER, "--test-case=" + case], cwd=ROOT,
                            capture_output=True, timeout=60)
    log = result.stdout + result.stderr
    if result.returncode or not re.search(rb"test cases:\s+1\s*\|\s*1 passed", log):
        print(log[:800:].decode(errors="replace"))
        return False
    return True


def check(name, flags):
    source = SUITE / (name + ".luau")
    original = source.read_bytes()
    case = CASES[name]
    if not run(case):
        return "host"
    generated = ROOT / "target" / (name + ".native.luau")
    build = subprocess.run([EXE, source, generated, "--vm", "--seed", "77", *flags], cwd=ROOT)
    if build.returncode:
        return "build"
    try:
        source.write_bytes(generated.read_bytes())
        return "pass" if run(case) else "runtime"
    finally:
        source.write_bytes(original)


if __name__ == "__main__":
    results = {}
    flags = [arg for arg in sys.argv[1:] if arg == "--debug-names"]
    for name in [arg for arg in sys.argv[1:] if arg not in flags] or CASES:
        if name not in CASES:
            sys.exit("Unknown test " + name)
        try:
            results[name] = check(name, flags)
        except subprocess.TimeoutExpired:
            results[name] = 'timeout'
        print(name, results[name], flush=True)
    print(results)
    sys.exit(int(set(results.values()) != {"pass"}))
