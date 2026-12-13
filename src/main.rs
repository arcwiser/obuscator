use full_moon::tokenizer::TokenReference;
use full_moon::visitors::Visitor;
use std::{collections::HashSet, env, fs};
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
    fn byte(&mut self) -> u8 {
        self.next() as u8
    }
    fn name(&mut self, used: &mut HashSet<String>) -> String {
        loop {
            let name = format!("_O{:016x}", self.next());
            if used.insert(name.clone()) {
                return name;
            }
        }
    }
}

fn decode(raw: &str) -> Result<Vec<u8>, String> {
    let b = raw.as_bytes();
    if b.first() == Some(&b'[') {
        let depth = b.iter().skip(1).take_while(|&&x| x == b'=').count();
        let open = depth + 2;
        if b.get(open - 1) != Some(&b'[') || b.len() < open * 2 {
            return Err("invalid long string".into());
        }
        let mut value = b[open..b.len() - open].to_vec();
        if value.starts_with(b"\r\n") {
            value.drain(..2);
        } else if value.starts_with(b"\n") {
            value.drain(..1);
        }
        return Ok(value);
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
    let ast = full_moon::parse(source).map_err(|e| format!("source parse failed: {e:?}"))?;
    let mut collector = Strings {
        values: Vec::new(),
        type_depth: 0,
    };
    collector.visit_ast(&ast);
    collector.values.sort_by_key(|x| x.0);
    collector.values.dedup_by_key(|x| x.0);
    let mut rng = Rng(if seed == 0 { 0x9e3779b97f4a7c15 } else { seed });
    let mut used = HashSet::new();
    for word in source.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        used.insert(word.to_string());
    }
    let table = rng.name(&mut used);
    let vm = rng.name(&mut used);
    let cache = rng.name(&mut used);
    let code = rng.name(&mut used);
    let stack = rng.name(&mut used);
    let push = rng.byte() % 80 + 1;
    let xor = push + 80;
    let write = push + 160;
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
        let expr = format!("{vm}({id})");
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
    let mut output = format!("-- generated by luau_obfuscator\nlocal {table}={{\n");
    for value in &values {
        output.push('{');
        for byte in value {
            let key = rng.byte();
            output.push_str(&format!("{push},{},{xor},{key},{write},0,", byte ^ key));
        }
        output.push_str("},\n");
    }
    output.push_str(&format!(
        "}}\nlocal {cache}: {{[number]: string}}={{}}\nlocal function {vm}(n: number): string\n"
    ));
    output.push_str(&format!(
        "local cached={cache}[n]; if cached~=nil then return cached end\n"
    ));
    output.push_str(&format!(
        "local {code}={table}[n]; local {stack}={{}}; local result={{}}; local top=0\n"
    ));
    output.push_str(&format!(
        "for pc=1,#{code},2 do local op={code}[pc]; local arg={code}[pc+1]\n"
    ));
    output.push_str(&format!("if op=={push} then top+=1; {stack}[top]=arg\n"));
    output.push_str(&format!(
        "elseif op=={xor} then {stack}[top]=bit32.bxor({stack}[top],arg)\n"
    ));
    output.push_str(&format!("elseif op=={write} then result[#result+1]=string.char({stack}[top]); {stack}[top]=nil; top-=1\n"));
    output.push_str("else error('invalid VM opcode') end end\n");
    output.push_str(&format!(
        "local value=table.concat(result); {cache}[n]=value; return value end\n"
    ));
    output.push_str(&body);
    full_moon::parse(&output).map_err(|e| format!("generated parse failed: {e:?}"))?;
    Ok(output)
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let input = args
        .next()
        .ok_or("usage: luau_obfuscator <input.luau> <output.luau> [--seed <u64>]")?;
    let output = args.next().ok_or("missing output path")?;
    let mut seed = 0x6a09e667f3bcc909;
    let mut vm_mode = false;
    let mut compiler = "tools/luau/luau-compile.exe".to_string();
    while let Some(option) = args.next() {
        match option.as_str() {
            "--seed" => {
                seed = args
                    .next()
                    .ok_or("missing seed")?
                    .parse()
                    .map_err(|e: std::num::ParseIntError| e.to_string())?
            }
            "--vm" => vm_mode = true,
            "--compiler" => compiler = args.next().ok_or("missing compiler path")?,
            _ => return Err(format!("unknown option: {option}")),
        }
    }
    if let (Ok(a), Ok(b)) = (fs::canonicalize(&input), fs::canonicalize(&output))
        && a == b
    {
        return Err("choose a separate output file".into());
    }
    let source = fs::read_to_string(&input).map_err(|e| format!("{input}: {e}"))?;
    let transformed = if vm_mode {
        let code = whole_vm::compile(&compiler, &input)?;
        emit(&code, seed)?
    } else {
        emit(&source, seed)?
    };
    fs::write(&output, transformed).map_err(|e| format!("{output}: {e}"))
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
    fn literals_decode() {
        assert_eq!(
            decode(r#""a\n\x42\u{1F600}""#).unwrap(),
            "a\nB😀".as_bytes()
        );
        assert_eq!(decode("[=[\nhello]=]").unwrap(), b"hello");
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
    fn bad_luau_is_rejected() {
        assert!(emit("local =", 1).is_err());
    }
}
