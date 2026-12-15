# Luau obfuscator

Extract the Windows build into one folder. Keep both executables together. Run the following command in PowerShell from that folder.

```powershell
.\luau_obfuscator.exe input.luau output.luau
```

The default mode translates the whole script into VM instructions. Generated scripts use ordinary Luau without loadstring. Earlier releases defaulted to rewriting string literals only. Use `--source` for that behavior.

Default VM output is a single line without comments. The optional `--source` mode keeps comments, directives and line breaks so that runtime errors retain their original line numbers.

## Numeric bytecode and native Windows execution

Use the Rust CLI to export a single comma-separated line of decimal Luau 0.750 bytecode bytes. This includes instruction words, constants and metadata. The exporter checks the input syntax and verifies that the numbers reproduce the compiler bytes exactly.

```powershell
target/windows/luau_obfuscator.exe tests/native_yes.luau target/program.inc --bytecode-numbers
```

For a Windows executable, run the following from the repository root in a Visual Studio 2022 developer shell with CMake and the C++ build tools. Install the Luau tools as described below first. Skip the clone if you already have a clean 0.750 checkout there.

```powershell
cargo build --release --locked
./scripts/package.ps1
git clone --depth 1 --branch 0.750 https://github.com/luau-lang/luau.git target/native-suite
cmake -S native -B target/numeric -G "Visual Studio 17 2022" -A x64 "-DSCRIPT=$PWD/tests/native_yes.luau"
cmake --build target/numeric --config Release --target luau_program
./target/numeric/Release/luau_program.exe
```

CMake runs the exporter for the selected script and embeds `target/numeric/program.inc` at build time. The executable uses Luau's native JIT at startup and reports a failure if native compilation is unavailable. It provides the standard Luau libraries without Roblox services or a module loader. Use trusted inputs and matching compiler and runtime versions. Include both license files from `third-party/luau` when distributing a build.

The numeric file is a C++ initializer fragment. It cannot be pasted into Roblox. Bytecode is inspectable, including strings. Keep secrets and privileged operations server-side.

## Syntax checks

Every run checks the generated Luau with a Rust parser before replacing the destination. VM mode also compiles the staged file with `luau-compile --null`. Source mode and standalone checks use that second check when the compiler is installed or supplied with `--compiler PATH`. The Rust parser alone cannot catch every compiler restriction, such as a `break` outside a loop.

To check a saved file without running it or changing it, use

```powershell
.\luau_obfuscator.exe --check output.luau
```

A failed check exits with code 1 and leaves any existing output untouched. Use a Luau editor for generated files. Lua parsers may reject Luau syntax such as type annotations and conditional expressions.

## Building from source

Use Rust 1.100 and Cargo.

```powershell
cargo build --locked --release
.\target\release\luau_obfuscator.exe input.luau output.luau --vm --seed 42
```

Use a separate output path. For VM mode, extract the [Luau 0.750 Windows tools](https://github.com/luau-lang/luau/releases/tag/0.750) into tools/luau or pass --compiler with the path to luau-compile. Run from the project root.

- By default or with --vm the tool translates compiler output into register instructions and embeds a Luau interpreter. This experimental mode supports branches, arithmetic, tables, closures, loops, varargs and multiple returns.
- With --source it rewrites runtime string literals with a shared table decoded at startup and keeps source structure and types. This mode needs no external compiler. Scripts without eligible literals pass through unchanged with a warning.
- For debugging, add `--vm --debug-names`. Functions with the same name share an interpreter body for tracebacks and keep separate instructions and captures. Each distinct name can still significantly increase file size. The default VM omits those names. Userdata method identifiers remain visible to support native colon calls.
- Use --seed with an unsigned decimal integer for reproducible builds. The default seed varies between runs. Generated scripts with rewritten strings require Luau's buffer library. The packed string pool is reversible, and anyone with the script can inspect the decoded values at runtime. Keep secrets and authoritative logic on the server.

## Continuous builds

Each push to main runs source mode and all three VM optimization levels on Windows. Successful runs publish the executable as a downloadable artifact under [Test and publish](https://github.com/arcwiser/obuscator/actions/workflows/build.yml). The artifact includes the pinned Luau compiler, its license notices and this README.

## Verification

Run `cargo test --locked` for Rust tests and `.\scripts\test.ps1` with the Windows tools for compilation, analysis and output comparisons across both modes.

VM mode reads Luau 0.750 binary bytecode version 14 at optimization levels `-O0` (default), `-O1`, and `-O2`. Other compiler formats are rejected. VM mode handles three-component vector constants and cached userdata keys. Optimized builds can reuse function objects, so compare the output with an original compiled at the same optimization level. The CLI rejects unsupported bytecode. Experimental class instructions, coverage probes, debugger breaks, runtime prototype guards and native dispatch are outside the supported instruction set. Stack inspection, protected iterators, userdata methods and debug information may differ. Test scripts in Studio before shipping. The automated suite runs standalone Luau.

## Independent recovery test

The register VM combines a constant load and arithmetic into one instruction when a branch cannot enter the pair. It also embeds capture descriptors in closure instructions and specializes small calls and directly forwards variable-length argument lists between adjacent calls. The translator resolves branch destinations after grouping instructions.

Two reviewers were each given only the generated version of a small stateful module, one before and one after this change. Both recovered its behavior. The test script replays the final reconstruction against the original and freshly generated code for 10,000 state transitions. This checks equivalence on that sample. It does not measure the difficulty of reverse engineering future builds. Anyone receiving the generated script also receives the interpreter. Keep authoritative balance changes and validation in server-only code.

## Upstream compatibility checks

After the Windows test run, use Python 3 and a checkout of the matching Luau release to compare selected upstream scripts. The full selection includes a memory-intensive recursion stress test. For a smaller run, pass individual names such as `python scripts/conformance.py math locals sort`.

```powershell
git clone --depth 1 --branch 0.750 https://github.com/luau-lang/luau.git target/luau-upstream
python scripts/conformance.py
```

The harness executes each original first. A host failure means standalone Luau could not run the original. All failures produce a nonzero exit status. Output comparisons normalize memory addresses in events while preserving repeated references, and elapsed times and comparison counts in sort.

The 21 scripts that ran under standalone Luau matched at each optimization level, including the recursive calls stress test. The other 11 failed in standalone Luau before translation. Pass `-O1` or `-O2` to the Python harness to repeat the optimized checks.

### Native host checks

Use a dedicated checkout of Luau 0.750 and a Visual Studio x64 developer shell with CMake, Ninja and Python 3.10 or newer. The runner embeds its checkout path at build time. The script temporarily replaces one test at a time in that checkout and restores it in a finally block. Do not run tests concurrently against that directory.

```powershell
git clone --depth 1 --branch 0.750 https://github.com/luau-lang/luau.git target/native-suite
cmake -S target/native-suite -B target/native-build -G Ninja -DCMAKE_BUILD_TYPE=Release "-DCMAKE_CXX_FLAGS_RELEASE=/Od /DNDEBUG /bigobj" -DCMAKE_EXE_LINKER_FLAGS_RELEASE=/STACK:16777216
cmake --build target/native-build --target Luau.Conformance --parallel 6
python scripts/native_conformance.py --debug-names
git -C target/native-suite status --short
```

All 11 host-dependent cases passed locally with the native runner at `-O0` and debug names enabled. The protected-call case checks exact traceback names, so it fails with names omitted. These 11 checks complement the 21 standalone comparisons. They do not cover every compiler instruction, the Roblox engine, or every optimization setting.
