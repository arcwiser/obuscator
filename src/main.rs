use full_moon::tokenizer::TokenReference;
use full_moon::visitors::Visitor;
use std::{collections::HashSet, env, fs};
mod syntax;
mod whole_vm;

#[derive(Default)]
struct Strings {
    values: Vec<(usize, usize, String, bool)>,
    type_depth: usize,
}
impl Strings {
    fn record(&mut self, t: &TokenReference, shorthand: bool) {
        if self.type_depth == 0 {
            self.values.push((
                t.token().start_position().bytes(),
                t.token().end_position().bytes(),
                t.token().to_string(),
                shorthand,
            ));
        }
    }
}
impl Visitor for Strings {
    fn visit_type_info(&mut self, _: &full_moon::ast::luau::TypeInfo) {
        self.type_depth += 1;
    }
    fn visit_type_info_end(&mut self, _: &full_moon::ast::luau::TypeInfo) {
        self.type_depth -= 1;
    }
    fn visit_expression(&mut self, e: &full_moon::ast::Expression) {
        if let full_moon::ast::Expression::String(t) = e {
            self.record(t, false)
        }
    }
    fn visit_function_args(&mut self, e: &full_moon::ast::FunctionArgs) {
        if let full_moon::ast::FunctionArgs::String(t) = e {
            self.record(t, true)
        }
    }
}
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn pool_name(source: &str) -> String {
    // Only retain potential collisions, borrowing names from the input.
    let used: HashSet<_> = source
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|word| word.starts_with("_s"))
        .collect();
    let mut name = "_s".to_owned();
    let mut suffix = 0usize;
    while used.contains(name.as_str()) {
        name = format!("_s{suffix}");
        suffix += 1;
    }
    name
}

fn decode(raw: &str) -> Result<Vec<u8>, String> {
    let b = raw.as_bytes();
    if b.first() == Some(&b'[') {
        let depth = b.iter().skip(1).take_while(|&&x| x == b'=').count();
        let open = depth + 2;
        if b.get(open - 1) != Some(&b'[') || b.len() < open * 2 {
            return Err("invalid long string".into());
        }
        let value = raw.get(open..b.len() - open).ok_or("invalid long string")?;
        let value = value
            .strip_prefix("\r\n")
            .or_else(|| value.strip_prefix('\n'))
            .unwrap_or(value);
        return Ok(value.replace("\r\n", "\n").into_bytes());
    }
    if b.len() < 2 || !matches!(b[0], b'\'' | b'"') {
        return Err("invalid quoted string".into());
    }
    let mut out = Vec::new();
    let mut i = 1;
    while i + 1 < b.len() {
        if b[i] != b'\\' {
            out.push(b[i]);
            i += 1;
            continue;
        }
        i += 1;
        let c = *b.get(i).ok_or("truncated escape")?;
        match c {
            b'a' => out.push(7),
            b'b' => out.push(8),
            b'f' => out.push(12),
            b'n' => out.push(10),
            b'r' => out.push(13),
            b't' => out.push(9),
            b'v' => out.push(11),
            b'\\' | b'\'' | b'"' => out.push(c),
            b'\n' => out.push(10),
            b'\r' => {
                out.push(10);
                if b.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
            }
            b'z' => {
                i += 1;
                while i + 1 < b.len() && b[i].is_ascii_whitespace() {
                    i += 1;
                }
                continue;
            }
            b'x' => {
                let digits = b.get(i + 1..i + 3).ok_or("truncated hex escape")?;
                out.push(
                    u8::from_str_radix(std::str::from_utf8(digits).map_err(|e| e.to_string())?, 16)
                        .map_err(|e| e.to_string())?,
                );
                i += 2;
            }
            b'u' => {
                if b.get(i + 1) != Some(&b'{') {
                    return Err("invalid Unicode escape".into());
                }
                let start = i + 2;
                let end = b[start..]
                    .iter()
                    .position(|&x| x == b'}')
                    .ok_or("unclosed Unicode escape")?
                    + start;
                let scalar = u32::from_str_radix(
                    std::str::from_utf8(&b[start..end]).map_err(|e| e.to_string())?,
                    16,
                )
                .map_err(|e| e.to_string())?;
                let ch = char::from_u32(scalar).ok_or("invalid Unicode scalar")?;
                let mut buffer = [0; 4];
                out.extend_from_slice(ch.encode_utf8(&mut buffer).as_bytes());
                i = end;
            }
            b'0'..=b'9' => {
                let start = i;
                while i + 1 < b.len() && i < start + 3 && b[i].is_ascii_digit() {
                    i += 1;
                }
                let value: u16 = std::str::from_utf8(&b[start..i])
                    .map_err(|e| e.to_string())?
                    .parse()
                    .map_err(|e: std::num::ParseIntError| e.to_string())?;
                if value > 255 {
                    return Err("decimal escape exceeds 255".into());
                }
                out.push(value as u8);
                continue;
            }
            _ => return Err(format!("unsupported escape: {}", c as char)),
        }
        i += 1;
    }
    Ok(out)
}

fn emit(source: &str, seed: u64) -> Result<String, String> {
    use full_moon::node::Node;
    let ast = syntax::parse(source, "input")?;
    let mut collector = Strings {
        values: Vec::new(),
        type_depth: 0,
    };
    collector.visit_ast(&ast);
    collector.values.sort_by_key(|x| x.0);
    collector.values.dedup_by_key(|x| x.0);
    let mut rng = Rng(if seed == 0 { 0x9e3779b97f4a7c15 } else { seed });
    let table = pool_name(source);
    let mut values = Vec::new();
    let mut body = String::new();
    let mut cursor = 0;
    let mut pool = std::collections::HashMap::new();
    for (start, end, raw, short) in collector.values {
        body.push_str(source.get(cursor..start).ok_or("invalid token span")?);
        let bytes = decode(&raw)?;
        let id = *pool.entry(bytes.clone()).or_insert_with(|| {
            values.push(bytes);
            values.len()
        });
        // Keep physical line breaks inside the lookup so a following call
        // cannot become a separate statement after a multiline literal.
        let breaks: String = raw.chars().filter(|c| matches!(c, '\r' | '\n')).collect();
        let expr = format!("{table}[{id}{breaks}]");
        if short {
            body.push_str(&format!("({expr})"));
        } else {
            body.push_str(&format!(" {expr} "));
        }
        cursor = end;
    }
    body.push_str(&source[cursor..]);
    if values.is_empty() {
        return Ok(body);
    }
    // Leave all leading trivia intact, including directives after comments.
    let offset = ast
        .nodes()
        .tokens()
        .next()
        .ok_or("missing source token")?
        .token()
        .start_position()
        .bytes();
    let mut output = body[..offset].to_string();
    use std::fmt::Write;
    // One length-prefixed pool, with padding only after the last entry.
    // This is reversible serialization, not a place to store secrets.
    let count = values.len();
    let mut data = Vec::new();
    for value in values {
        let length = u32::try_from(value.len()).map_err(|_| "string too large")?;
        data.extend(length.to_le_bytes());
        data.extend(value);
    }
    data.resize(data.len().next_multiple_of(4), 0);
    let initial = rng.next() as u32;
    let mut state = initial;
    write!(
        output,
        "local {table} = table.create({count}); do local data = buffer.fromstring(\""
    )
    .unwrap();
    for &word in data.as_chunks::<4>().0 {
        let masked = u32::from_le_bytes(word) ^ state;
        for byte in masked.to_le_bytes() {
            write!(output, "\\{byte:03}").unwrap();
        }
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
    }
    // Keep the prelude on the first code line so diagnostics retain their lines.
    write!(
        output,
        "\"); local state = {initial}; \
        for i = 0, buffer.len(data)-4, 4 do \
            buffer.writeu32(data, i, bit32.bxor(buffer.readu32(data, i), state)); \
            state = (state * 1664525 + 1013904223) % 4294967296 \
        end; \
        local offset = 0; \
        for index = 1, {count} do \
            local size = buffer.readu32(data, offset); \
            {table}[index] = buffer.readstring(data, offset+4, size); \
            offset += 4 + size \
        end; \
        end; "
    )
    .unwrap();
    output.push_str(&body[offset..]);
    Ok(output)
}

fn bundled_compiler() -> Result<std::path::PathBuf, String> {
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let name = if cfg!(windows) {
        "luau-compile.exe"
    } else {
        "luau-compile"
    };
    let dir = exe.parent().ok_or("cannot locate executable directory")?;
    let adjacent = dir.join(name);
    if adjacent.is_file() {
        return Ok(adjacent);
    }
    // A Cargo build in this checkout can use the project's installed tools.
    if let Some(target) = dir.parent()
        && target.ends_with("target")
        && let Some(root) = target.parent()
    {
        let local = root.join("tools/luau").join(name);
        if local.is_file() {
            return Ok(local);
        }
    }
    Err(format!(
        "Luau 0.750 compiler missing. Extract {name} next to the executable or use --compiler PATH."
    ))
}

fn compact(source: &str) -> Result<String, String> {
    use full_moon::{
        node::Node,
        tokenizer::{Lexer, LexerResult, TokenType},
    };
    use std::fmt::Write;
    struct Boundaries(HashSet<usize>);
    impl Visitor for Boundaries {
        fn visit_block(&mut self, block: &full_moon::ast::Block) {
            for (stmt, semi) in block.stmts_with_semicolon() {
                if semi.is_none()
                    && let Some(pos) = stmt
                        .tokens()
                        .map(|t| t.token().end_position().bytes())
                        .max()
                {
                    self.0.insert(pos);
                }
            }
        }
    }
    let ast = syntax::parse(source, "generated Luau")?;
    let mut boundaries = Boundaries(HashSet::new());
    boundaries.visit_ast(&ast);
    let mut out = String::with_capacity(source.len());
    let mut end = 0;
    let mut lexer = Lexer::new(source, Default::default());
    while let Some(result) = lexer.consume() {
        let LexerResult::Ok(reference) = result else {
            return Err("cannot tokenize generated Luau".into());
        };
        let token = reference.token();
        let start = token.start_position().bytes();
        let raw = &source[start..token.end_position().bytes()];
        if raw.is_empty() {
            continue;
        }
        // Keep a separator where removing trivia could merge words or operators.
        if start > end
            && !out.is_empty()
            && !out.ends_with(['(', ',', ';', '{', ')', '}'])
            && !raw.starts_with(['(', ')', ',', ';', '{', '}', ']'])
        {
            out.push(' ');
        }
        if raw.contains(['\r', '\n']) {
            if !matches!(token.token_type(), TokenType::StringLiteral { .. }) {
                return Err("cannot compact multiline token safely; use --vm".into());
            }
            out.push('"');
            for byte in decode(raw)? {
                write!(out, "\\{byte:03}").unwrap();
            }
            out.push('"');
        } else {
            out.push_str(raw);
        }
        end = token.end_position().bytes();
        if boundaries.0.contains(&end) {
            out.push(';');
        }
    }
    Ok(out)
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    const HELP: &str = "usage: luau_obfuscator <input.luau> <output.luau> [--vm | --source] [-O0|-O1|-O2] [--debug-names] [--compiler PATH] [--seed U64]\n       luau_obfuscator <input.luau> <program.inc> --bytecode-numbers [-O0|-O1|-O2] [--compiler PATH]\n       luau_obfuscator --check <file.luau> [--compiler PATH]\nDefault: whole-program VM. Luau outputs are syntax checked. Numeric exports are verified byte for byte.";
    let input = args.next().ok_or(HELP)?;
    if matches!(input.as_str(), "-h" | "--help") {
        println!("{HELP}");
        return Ok(());
    }
    if input == "--check" {
        let output = args.next().ok_or("missing file to check")?;
        let compiler = match args.next().as_deref() {
            None => bundled_compiler().ok(),
            Some("--compiler") => Some(std::path::PathBuf::from(
                args.next().ok_or("missing compiler path")?,
            )),
            _ => return Err(HELP.into()),
        };
        if args.next().is_some() {
            return Err(HELP.into());
        }
        syntax::check(output.as_ref(), compiler.as_deref())?;
        let checks = if compiler.is_some() {
            "Rust parser and Luau compiler"
        } else {
            "Rust parser only"
        };
        println!("{output}: syntax OK ({checks})");
        return Ok(());
    }
    let output = args.next().ok_or("missing output path")?;
    use std::hash::{BuildHasher, RandomState};
    let mut seed = RandomState::new().hash_one(&input);
    let mut explicit_seed = false;
    let mut mode = None;
    let mut optimization = None;
    let mut debug_names = false;
    let mut compiler = None;
    while let Some(option) = args.next() {
        match option.as_str() {
            "--seed" => {
                explicit_seed = true;
                seed = args
                    .next()
                    .ok_or("missing seed")?
                    .parse()
                    .map_err(|e: std::num::ParseIntError| e.to_string())?
            }
            "-O0" | "-O1" | "-O2" => optimization = Some(option),
            "--debug-names" => debug_names = true,
            "--vm" | "--source" | "--bytecode-numbers" => {
                if mode.is_some() {
                    return Err("choose only one output mode".into());
                }
                mode = Some(option);
            }
            "--compiler" => {
                compiler = Some(std::path::PathBuf::from(
                    args.next().ok_or("missing compiler path")?,
                ))
            }
            _ => return Err(format!("unknown option: {option}")),
        }
    }
    if let (Ok(a), Ok(b)) = (fs::canonicalize(&input), fs::canonicalize(&output))
        && a == b
    {
        return Err("choose a separate output file".into());
    }
    let source_mode = mode.as_deref() == Some("--source");
    let compiler = compiler.or_else(|| bundled_compiler().ok());
    if mode.as_deref() == Some("--bytecode-numbers") {
        if debug_names || explicit_seed || !output.ends_with(".inc") {
            return Err(
                "--bytecode-numbers requires .inc output and does not use --seed or --debug-names"
                    .into(),
            );
        }
        let compiler = compiler.as_deref().ok_or("Luau compiler missing")?;
        let source = fs::read_to_string(&input).map_err(|e| format!("{input}: {e}"))?;
        syntax::parse(&source, &input)?;
        let bytes = whole_vm::bytecode(compiler, &input, optimization.as_deref().unwrap_or("-O1"))?;
        return syntax::publish_numbers(output.as_ref(), &bytes);
    }
    let transformed = if !source_mode {
        let compiler = compiler.as_deref().ok_or("Luau compiler missing: install luau-compile next to the executable or use --compiler PATH")?;
        let code = whole_vm::compile(
            compiler,
            &input,
            optimization.as_deref().unwrap_or("-O0"),
            debug_names,
        )?;
        emit(&code, seed)?
    } else {
        if optimization.is_some() || debug_names {
            return Err("--source cannot use VM compiler options".into());
        }
        let source = fs::read_to_string(&input).map_err(|e| format!("{input}: {e}"))?;
        let result = emit(&source, seed)?;
        if result == source {
            eprintln!("warning: --source found no eligible string literals");
        }
        result
    };
    let compacted = if source_mode {
        transformed
    } else {
        compact(&transformed)?
    };
    syntax::publish(output.as_ref(), &compacted, compiler.as_deref())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_preserves_literals_and_separates_minus_tokens() {
        let result =
            compact("-- header\nlocal --[[note]] x = 1 - -2\nprint('--ok', x) -- tail").unwrap();
        assert_eq!(result, "local x = 1 - -2;print('--ok',x);");
        assert_eq!(compact("-- only").unwrap(), "");
    }

    #[test]
    fn literals_decode() {
        assert_eq!(
            decode(r#""a\n\x42\u{1F600}""#).unwrap(),
            "a\nB😀".as_bytes()
        );
        assert_eq!(decode("[=[\nhello]=]").unwrap(), b"hello");
        assert_eq!(decode("[=[\r\na\r\nb\rc]=]").unwrap(), b"a\nb\rc");
        assert_eq!(decode(r#""a\z  \n b""#).unwrap(), b"a\n b");
    }
    #[test]
    fn generated_source_parses() {
        let source = "local x: \"tag\" = \"tag\"\nreturn x, 'hello', [=[world]=]";
        let output = emit(source, 42).unwrap();
        assert!(output.contains("bit32.bxor"));
        assert!(output.contains(": \"tag\""));
    }
    #[test]
    fn seed_is_reproducible_and_changes_encoding() {
        let source = "return 'secret', 'secret'";
        assert_eq!(emit(source, 7).unwrap(), emit(source, 7).unwrap());
        assert_ne!(emit(source, 7).unwrap(), emit(source, 8).unwrap());
    }
    #[test]
    fn short_pool_name_avoids_local_and_global_collisions() {
        let src = "local _s = 1; local function f(_s0) return _s1, 'hello' end";
        assert!(emit(src, 42).unwrap().starts_with("local _s2 = "));
        assert_eq!(pool_name("local _something = 1"), "_s");
    }
    #[test]
    fn repeated_strings_share_one_entry() {
        let result = emit("--!strict\nprint 'shared'\nreturn 'shared'", 1).unwrap();
        assert!(result.starts_with("--!strict\n"));
        assert!(!result.contains("shared"));
        assert_eq!(result.matches("[1]").count(), 2);
        assert!(!result.contains("[2]"));
    }
    #[test]
    fn preserves_source_lines_and_directives() {
        let header = "-- header\r\n--!strict\r\n--[[ license ]]\r\n";
        let source =
            format!("{header}local x = [=[first\r\nsecond]=]\r\nprint 'a\\z\n b'\nreturn x");
        let output = emit(&source, 17).unwrap();
        assert!(output.starts_with(header));
        assert_eq!(output.lines().count(), source.lines().count());
        assert!(output.lines().nth(5).unwrap().starts_with("print "));
        assert!(output.ends_with("\nreturn x"));
    }

    #[test]
    fn bad_luau_is_rejected() {
        assert!(emit("local =", 1).is_err());
    }
}
