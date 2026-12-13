# Luau obfuscator

Build with Rust 1.100 and Cargo. Generated scripts use ordinary Luau without loadstring.

```powershell
cargo build --locked --release
.\target\release\luau_obfuscator.exe input.luau output.luau --vm --seed 42
```

Use a separate output path. For VM mode, extract the [Luau 0.750 Windows tools](https://github.com/luau-lang/luau/releases/tag/0.750) into tools/luau or pass --compiler with the path to luau-compile. Run from the project root.

- With --vm the tool translates compiler output into register instructions and embeds a Luau interpreter. This experimental mode supports branches, arithmetic, tables, closures, loops, varargs and multiple returns.
- Without --vm it rewrites runtime string literals with a shared table decoded at startup and keeps source structure and types. This mode needs no external compiler.
- Use --seed with an unsigned decimal integer for reproducible builds. The default seed varies between runs. The masks are reversible. Keep private data on the server.

## Continuous builds

Each push to main runs both modes on Windows. Successful runs publish the executable as a downloadable artifact under [Test and publish](https://github.com/arcwiser/obuscator/actions/workflows/build.yml). The VM compiler is a separate download.

## Verification

Run `cargo test --locked` for Rust tests and `.\scripts\test.ps1` with the Windows tools for compilation, analysis and output comparisons across both modes.

VM mode reads Luau 0.750 binary bytecode version 14 at optimization level zero. Other compiler formats are rejected. Unsupported instructions cause errors. Stack inspection, protected iterators, userdata methods and debug information may differ. Test scripts in Studio before shipping. The automated suite runs standalone Luau.
