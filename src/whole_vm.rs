//! Reader for Luau 0.750 bytecode v14 emitted at -O0 through -O2. Only compiler output
//! is consumed. Generated scripts contain ordinary Luau data and functions.
use std::{fmt::Write, process::Command};
type Result<T> = std::result::Result<T, String>;
struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (v, rest) = self.0.split_at_checked(n).ok_or("truncated bytecode")?;
        self.0 = rest;
        Ok(v)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn word(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn var(&mut self) -> Result<usize> {
        let mut n = 0;
        for i in 0..5 {
            let v = self.byte()?;
            if i == 4 && v > 0x0f {
                return Err("oversized bytecode field".into());
            }
            n |= ((v & 127) as usize) << (7 * i);
            if v < 128 {
                return Ok(n);
            }
        }
        Err("oversized bytecode field".into())
    }
    fn block(&mut self) -> Result<&'a [u8]> {
        let n = self.var()?;
        self.take(n)
    }
}
fn literal(v: &[u8]) -> String {
    let mut s = String::from("\"");
    for b in v {
        write!(s, "\\{b:03}").unwrap()
    }
    s.push('"');
    s
}
fn constant(pool: &[String], i: usize) -> Result<&str> {
    pool.get(i)
        .map(String::as_str)
        .ok_or_else(|| format!("invalid constant {i}"))
}
fn numeric_literal(n: f64) -> String {
    if n.is_nan() {
        "(0/0)".into()
    } else if n == f64::INFINITY {
        "(1/0)".into()
    } else if n == f64::NEG_INFINITY {
        "(-1/0)".into()
    } else {
        format!("{n:?}")
    }
}
fn constants(r: &mut Reader, strings: &[String]) -> Result<Vec<String>> {
    let mut pool = Vec::new();
    for _ in 0..r.var()? {
        let tag = r.byte()?;
        let value = match tag {
            0 => "nil".into(),
            1 => (r.byte()? != 0).to_string(),
            2 => numeric_literal(f64::from_le_bytes(r.take(8)?.try_into().unwrap())),
            7 | 11 => {
                // Both formats store four lanes. The Roblox/CLI target has three.
                let mut xyz = Vec::new();
                for lane in 0..4 {
                    let n = if tag == 7 {
                        f32::from_bits(r.word()?) as f64
                    } else {
                        f64::from_le_bytes(r.take(8)?.try_into().unwrap())
                    };
                    if lane < 3 {
                        xyz.push(numeric_literal(n));
                    }
                }
                format!("vector.create({})", xyz.join(","))
            }
            3 => constant(strings, r.var()?)?.to_owned(),
            4 => {
                // The instruction also carries the full import path.
                r.word()?;
                "nil".into()
            }
            5 | 8 => {
                let mut t = String::from("{");
                let mut nil_keys = Vec::new();
                for _ in 0..r.var()? {
                    let key = constant(&pool, r.var()?)?;
                    // Luau reserves all hash slots before clearing literal nils.
                    // Dynamic fields are overwritten by subsequent instructions.
                    let index = if tag == 8 { r.word()? as i32 } else { -1 };
                    let value = if index < 0 {
                        "0"
                    } else {
                        constant(&pool, index as usize)?
                    };
                    let initial = if value == "nil" {
                        nil_keys.push(key);
                        "0"
                    } else {
                        value
                    };
                    write!(t, "[{key}]={initial},").unwrap();
                }
                t.push('}');
                if nil_keys.is_empty() {
                    t
                } else {
                    format!("_clearTemplateKeys({t},{{{}}})", nil_keys.join(","))
                }
            }
            6 => r.var()?.to_string(),
            _ => return Err(format!("unsupported constant tag {tag}")),
        };
        pool.push(value);
    }
    Ok(pool)
}
// PC offsets in Luau count 32-bit words, including auxiliary data. Our
// instructions can consume several words, so resolve branches in a second pass.
struct Instruction {
    pc: i64,
    op: u8,
    a: u8,
    b: u8,
    c: u8,
    d: i32,
    x: usize,
    branch: Option<i64>,
}
fn read_code(code: &[u8]) -> Result<Vec<Instruction>> {
    let mut words = Reader(code);
    let mut result = Vec::new();
    while !words.0.is_empty() {
        let pc = ((code.len() - words.0.len()) / 4) as i64 + 1;
        let word = words.word()?;
        let [op, a, b, c] = word.to_le_bytes();
        let d = (word as i32) >> 16;
        let branch = match op {
            3 => Some(pc + 1 + c as i64),
            23..=32 | 56..=59 | 61 | 76..=80 => Some(pc + 1 + d as i64),
            67 => Some(pc + 1 + ((word as i32) >> 8) as i64),
            _ => None,
        };
        let x = if matches!(op, 7 | 8 | 12 | 15 | 16 | 20 | 27..=32 | 53 | 55 | 58 | 60 | 66 | 74 | 75 | 77..=80 | 83..=88 | 90 | 91 | 93 | 94)
        {
            words.word()? as usize
        } else {
            0
        };
        // The upper half of userdata AUX is a native lookup cache, not a key.
        let (op, x) = match op {
            83 => (15, x & 0xffff),
            84 => (16, x & 0xffff),
            85 => (20, x & 0xffff),
            _ => (op, x),
        };
        result.push(Instruction {
            pc,
            op,
            a,
            b,
            c,
            d,
            x,
            branch,
        });
    }
    Ok(result)
}
fn line_numbers(r: &mut Reader, size: usize) -> Result<Vec<u32>> {
    if r.byte()? == 0 {
        return Ok(vec![0; size]);
    }
    let gap = r.byte()?;
    if gap > 31 {
        return Err("invalid line interval".into());
    }
    let offsets = r.take(size)?;
    let mut lines = Vec::with_capacity(size);
    let mut base = 0u32;
    let mut delta = 0u8;
    for (index, &byte) in offsets.iter().enumerate() {
        if index % (1usize << gap) == 0 {
            base = base.wrapping_add(r.word()?);
        }
        delta = delta.wrapping_add(byte);
        lines.push(base.wrapping_add(delta as u32));
    }
    Ok(lines)
}
fn proto(r: &mut Reader, strings: &[String], out: &mut String) -> Result<usize> {
    let params = r.take(5)?[1];
    r.block()?; // type information
    let size = r.var()?;
    let code = r.take(size.checked_mul(4).ok_or("instruction size overflow")?)?;
    let pool = constants(r, strings)?;
    let children = (0..r.var()?).map(|_| r.var()).collect::<Result<Vec<_>>>()?;
    writeln!(out, "{{[0]={params}}}").unwrap();
    r.var()?; // definition line
    let name = r.var()?;
    let lines = line_numbers(r, size)?;
    let instructions = read_code(code)?;
    let mut targets = std::collections::HashMap::new();
    for dest in instructions.iter().filter_map(|i| i.branch) {
        *targets.entry(dest).or_insert(0usize) += 1;
    }
    let mut pcs = std::collections::HashMap::new();
    let mut groups = Vec::new();
    let mut index = 0;
    while index < instructions.len() {
        let i = &instructions[index];
        pcs.insert(i.pc, groups.len() + 1);
        let start = index;
        index += 1;
        // Native call hints precede a portable fallback. PREPVARARGS is
        // handled at frame entry. Record the PC before skipping so branches
        // into a run of hints land on the next emitted instruction.
        if matches!(i.op, 0 | 60 | 65 | 68 | 73..=75 | 89)
            || (i.op == 6 && i.a == i.b)
            || (i.op == 23 && i.d == 0)
        {
            continue;
        }
        if i.op == 19 || i.op == 64 {
            while index < instructions.len() && instructions[index].op == 70 {
                index += 1;
            }
        } else if matches!(i.op, 2..=5 | 66)
            && let Some(next) = instructions.get(index)
            && ((next.op == 8 && next.a == i.a)
                || (matches!(next.op, 27 | 30) && next.x == usize::from(i.a)))
            && (if i.op == 3 {
                // LOADB with zero skip already contributes one incoming edge.
                i.c == 0 && targets.get(&next.pc) == Some(&1)
            } else {
                !targets.contains_key(&next.pc)
            })
        {
            index += 1;
        } else if i.op == 7
            && let Some(next) = instructions.get(index)
            && next.op == 7
            && !targets.contains_key(&next.pc)
        {
            // Global reads can have side effects, so keep both in source order.
            index += 1;
        } else if i.op == 20
            && let Some(next) = instructions.get(index)
            && matches!(next.op, 21 | 87)
            && next.a == i.a
            && (2..=4).contains(&next.b)
            && (1..=2).contains(&next.c)
            && !targets.contains_key(&next.pc)
        {
            // NAMECALL already has its arguments in place above self.
            index += 1;
        } else if let Some(next) = instructions.get(index)
            && ((i.op == 6 && matches!(next.op, 25 | 26) && next.a == i.a)
                || (i.op == 50 && next.op == 50 && next.b == i.a))
            && !targets.contains_key(&next.pc)
        {
            // MOVE + truth test, or the two NOTs of a boolean conversion.
            index += 1;
        } else if matches!(i.op, 27..=32 | 77..=80)
            && let Some([no, yes]) = instructions.get(index..index + 2)
            && (no.op, no.b, no.c) == (3, 0, 1)
            && (yes.op, yes.b, yes.c) == (3, 1, 0)
            && no.a == yes.a
            && i.branch == Some(yes.pc)
            && !targets.contains_key(&no.pc)
            && targets.get(&yes.pc) == Some(&1)
        {
            // Both LOADBs converge on the next instruction. Only this
            // comparison may enter the true arm.
            index += 2;
        } else if ((i.op == 63 && i.b == 0 && params == 0) || (matches!(i.op, 21 | 87) && i.c == 0))
            && let Some(next) = instructions.get(index)
            && next.op == 22
            && next.b == 0
            && !targets.contains_key(&next.pc)
            && (if i.op == 63 {
                matches!(i.a.checked_sub(next.a), Some(0..=2))
            } else {
                i.a == next.a
            })
        {
            index += 1;
        } else if matches!(i.op, 21 | 87)
            && i.c == 0
            && let Some(next) = instructions.get(index)
            && matches!(next.op, 21 | 87)
            && next.b == 0
            && next.c != 0
            && matches!(i.a.checked_sub(next.a), Some(1..=3))
            && !targets.contains_key(&next.pc)
        {
            // The consumer takes every producer result, possibly after up to two
            // fixed arguments. Forward on the host stack, including nil holes.
            index += 1;
        } else if matches!(i.op, 21 | 87)
            && i.c == 0
            && let Some([hint, import, call]) = instructions.get(index..index + 3)
            && hint.op == 89
            && import.op == 12
            && import.x >> 30 == 1
            && import.a == call.a
            && matches!(call.op, 21 | 87)
            && call.b == 0
            && call.c != 0
            && matches!(i.a.checked_sub(call.a), Some(2 | 3))
            && [hint, import, call]
                .iter()
                .all(|ins| !targets.contains_key(&ins.pc))
        {
            // FASTPCALL and a single global import separate the two calls.
            index += 3;
        } else if i.op == 11
            && let Some(next) = instructions.get(index)
            && next.op == 22
            && (1..=6).contains(&next.b)
            && !targets.contains_key(&next.pc)
        {
            // Captures already own independent cells. A terminal fixed return
            // can read through them without restoring the discarded frame.
            index += 1;
        } else if i.op == 4
            && let Some(next) = instructions.get(index)
            && next.op == 22
            && next.a == i.a
            && next.b == 2
            && !targets.contains_key(&next.pc)
        {
            // LOADN followed by a single-result RETURN.
            index += 1;
        } else if i.op == 5
            && let Some(next) = instructions.get(index)
            && !targets.contains_key(&next.pc)
            && matches!(next.op, 33..=38)
            && (next.b == i.a || next.c == i.a)
        {
            index += 1;
        }
        groups.push(&instructions[start..index]);
    }
    // Bound each initializer so large programs fit native codegen limits.
    for chunk in groups.chunks(128) {
        out.push_str("do local function fill(t: any)\n");
        for &group in chunk {
            let Instruction {
                op,
                a,
                b,
                c,
                d,
                x,
                branch,
                pc,
            } = group[0];
            let comparison = group.len() == 3 && matches!(op, 27..=32 | 77..=80);
            let short_circuit = op == 6 && group.len() == 2;
            let literal_pair =
                group.len() == 2 && matches!(op, 2..=5 | 66) && matches!(group[1].op, 8 | 27 | 30);
            let destination = if comparison || short_circuit || literal_pair {
                group[1].branch
            } else {
                branch
            };
            let target = match destination {
                Some(dest) => *pcs
                    .get(&dest)
                    .filter(|&&slot| slot <= groups.len())
                    .ok_or_else(|| format!("invalid branch target {dest}"))?,
                None => 0,
            };
            let k = |i| constant(&pool, i);
            let line = lines[pc as usize - 1];
            let args = match op {
                21 | 87 if group.len() == 4 => {
                    let call = &group[3];
                    let name = k((group[2].x >> 20) & 1023)?;
                    format!(
                        "82,{a},{},{},{},{name},{line}",
                        b as i16 - 1,
                        call.a,
                        call.c - 1
                    )
                }
                21 | 87 if group.len() == 2 && group[1].op == 22 => {
                    format!("64,{a},{},{line}", b as i16 - 1)
                }
                21 | 87 if group.len() == 2 => {
                    let consumer = &group[1];
                    format!(
                        "58,{a},{},{},{},{line},{}",
                        b as i16 - 1,
                        consumer.a,
                        consumer.c - 1,
                        lines[consumer.pc as usize - 1]
                    )
                }
                2..=5 | 66 if literal_pair => {
                    let value = match op {
                        2 => "nil".into(),
                        3 => (b != 0).to_string(),
                        4 => d.to_string(),
                        5 => k(d as usize)?.to_owned(),
                        66 => k(x)?.to_owned(),
                        _ => unreachable!(),
                    };
                    let next = &group[1];
                    match next.op {
                        8 => format!("97,{a},{value},{}", k(next.x)?),
                        27 => format!("98,{a},{value},{},{target}", next.a),
                        30 => format!("99,{a},{value},{},{target}", next.a),
                        _ => unreachable!(),
                    }
                }
                5 if group.len() == 2 => {
                    let math = &group[1];
                    format!(
                        "55,{a},{},{},{},{},{}",
                        k(d as usize)?,
                        math.a,
                        math.b,
                        math.c,
                        math.op - 33
                    )
                }
                19 | 64 => {
                    let child = if op == 19 {
                        children.get(d as usize).ok_or("invalid child")?.to_string()
                    } else {
                        k(d as usize)?.to_owned()
                    };
                    let mut args = format!("{},{a},{child}", if op == 64 { 65 } else { 56 });
                    for capture in &group[1..] {
                        if capture.a > 2 {
                            return Err("invalid capture".into());
                        }
                        write!(args, ",{}", capture.a as u16 * 256 + capture.b as u16).unwrap();
                    }
                    args
                }
                21 | 87 if (1..=4).contains(&b) && (1..=2).contains(&c) => {
                    format!("57,{a},{},{},{line}", b - 1, c - 1)
                }
                12 => {
                    let count = x >> 30;
                    if count == 0 {
                        return Err("empty import".into());
                    }
                    let mut import = format!("59,{a}");
                    for i in 0..count {
                        write!(import, ",{}", k((x >> (20 - 10 * i)) & 1023)?).unwrap();
                    }
                    import
                }
                // Constant operations carry a literal directly in operand C.
                // For reverse subtraction and division the literal is on the left.
                39..=44 | 47 | 48 | 82 => {
                    let opcode = match op {
                        39..=44 => op + 28,
                        47 => 73,
                        48 => 74,
                        82 => 75,
                        _ => unreachable!(),
                    };
                    format!("{opcode},{a},{b},{}", k(c as usize)?)
                }
                71 | 72 => format!("{},{a},{c},{}", op + 5, k(b as usize)?),
                77..=80 => {
                    let value = match op {
                        77 => "nil",
                        78 if x & 1 == 0 => "false",
                        78 => "true",
                        _ => k(x & 0xffffff)?,
                    };
                    if comparison {
                        format!("{},{},{a},{value}", 90 + (x >> 31), group[1].a)
                    } else {
                        format!("62,{a},{target},{},{value}", x >> 31)
                    }
                }
                2 => format!("2,{a}"),
                3 => format!("3,{a},{b},{target}"),
                4 if group.len() == 2 => format!("66,{a},{d}"),
                4 => format!("4,{a},{d}"),
                5 | 66 => format!("5,{a},{}", k(if op == 5 { d as usize } else { x })?),
                6 if short_circuit => format!("{},{a},{b},{target}", group[1].op + 67),
                6 => format!("6,{a},{b}"),
                7 if group.len() == 2 => {
                    format!("96,{a},{},{},{}", k(x)?, group[1].a, k(group[1].x)?)
                }
                7 | 8 => format!("{op},{a},{}", k(x)?),
                9 | 10 => format!("{},{a},{b}", op + 36),
                11 if group.len() == 2 => format!("83,{},{}", group[1].a, group[1].b - 1),
                11 => format!("48,{a}"),
                13 | 14 => format!("{},{a},{b},{c}", op - 4),
                15 | 16 => format!("{},{a},{b},{}", op - 4, k(x)?),
                20 => {
                    let key = k(x)?;
                    let name = String::from_utf8(super::decode(key)?)
                        .map_err(|_| "invalid method name")?;
                    if name.is_empty()
                        || !name.bytes().enumerate().all(|(i, ch)| {
                            ch == b'_' || ch.is_ascii_alphabetic() || (i > 0 && ch.is_ascii_digit())
                        })
                    {
                        return Err("invalid method identifier".into());
                    }
                    let method = format!(
                        "{a},{b},{key},function(obj: any, ...) return obj:{name}(...) end,{line}"
                    );
                    if group.len() == 2 {
                        let call = &group[1];
                        format!("95,{method},{},{}", call.b - 2, call.c - 1)
                    } else {
                        format!("41,{method}")
                    }
                }
                17 | 18 => format!("{},{a},{b},{}", op - 4, c as u16 + 1),
                21 | 87 if (1..=5).contains(&c) => {
                    format!("81,{a},{},{},{line}", b as i16 - 1, c - 1)
                }
                21 | 87 => format!("18,{a},{},{},{line}", b as i16 - 1, c as i16 - 1),
                22 => format!("20,{a},{}", b as i16 - 1),
                23 | 24 => format!("21,{target}"),
                25 | 26 => format!("{},{a},{target}", op - 2),
                27..=32 if comparison => format!("{},{},{a},{x}", op + 57, group[1].a),
                27..=32 => format!(
                    "{},{a},{x},{target}",
                    [25, 28, 27, 26, 30, 29][(op - 27) as usize]
                ),
                33..=38 => format!("{},{a},{b},{c}", op - 2),
                45 | 46 => format!("{},{a},{b},{c}", op + 8),
                49 => format!("37,{a},{b},{c}"),
                50 if group.len() == 2 => format!("94,{a},{b},{}", group[1].a),
                50..=52 => format!("{},{a},{b}", op - 12),
                53 if x == 0 && (1..=10).contains(&b) => {
                    let mut table = String::from("{");
                    for i in 1..=(1usize << (b - 1)) {
                        write!(table, "[-{i}]=true,").unwrap();
                    }
                    table.push('}');
                    format!("15,{a},0,{table}")
                }
                53 => format!("15,{a},{x}"),
                54 => format!("44,{a},{}", k(d as usize)?),
                55 => format!("16,{a},{b},{},{x}", c as i16 - 1),
                56 => format!("42,{a},{target},{}", lines[pc as usize - 1]),
                57 => format!("43,{a},{target}"),
                58 => match x & 255 {
                    1 => format!("79,{a},{target}"),
                    2 => format!("80,{a},{target}"),
                    count => format!("51,{a},{target},{count}"),
                },
                59 | 61 | 76 => format!("50,{a},{target},{}", lines[pc as usize - 1]),
                63 if group.len() == 2 => format!("63,{},{}", group[1].a, a - group[1].a),
                63 if (2..=5).contains(&b) => format!("78,{a},{},{params}", b - 1),
                63 => format!("49,{a},{}", b as i16 - 1),
                67 => format!("21,{target}"),
                81 => format!("52,{a},{b},{c}"),
                _ => return Err(format!("unsupported opcode {op} at word {pc}")),
            };
            writeln!(out, "t[{}]={{{args}}}", pcs[&pc]).unwrap();
        }
        out.push_str("end\nfill(block)\nend\n");
    }
    Ok(name)
}

fn translate(data: &[u8], debug_names: bool) -> Result<String> {
    let mut r = Reader(data);
    if r.take(2)? != [14, 3] {
        return Err("expected Luau 0.750 bytecode v14".into());
    }
    let mut strings = vec![String::new()];
    for _ in 0..r.var()? {
        strings.push(literal(r.block()?));
    }
    while r.byte()? != 0 {
        r.var()?;
    }
    let n = r.var()?;
    let mut program = String::from("{}\n");
    let mut named = String::new();
    let mut frame_names = std::collections::HashSet::new();
    let template = include_str!("../runtime/whole_vm.luau");
    let body = include_str!("../runtime/frame.luau");
    for i in 0..n {
        program.push_str("do local block: any = ");
        let name = proto(&mut Reader(r.block()?), &strings, &mut program)
            .map_err(|e| format!("function {i}: {e}"))?;
        if debug_names && name != 0 {
            // Luau interns names across prototypes. Share the executable body
            // while make() still binds a distinct proto and upvalue table.
            writeln!(program, "block[-1]={name}").unwrap();
            if frame_names.insert(name) {
                let id = String::from_utf8(super::decode(constant(&strings, name)?)?)
                    .map_err(|_| "invalid debug name")?;
                if !id.is_empty()
                    && id.bytes().enumerate().all(|(i, ch)| {
                        ch == b'_' || ch.is_ascii_alphabetic() || (i > 0 && ch.is_ascii_digit())
                    })
                    && full_moon::parse(&format!("function t.{id}() end")).is_ok()
                {
                    if named.is_empty() {
                        named.push_str("local frameName = program[proto][-1]\n");
                    }
                    writeln!(named,"if frameName == {name} then\nlocal t: any = {{}}\nfunction t.{id}(...): ...any\n{body}\nend\nreturn t.{id}\nend").unwrap();
                }
            }
        }
        writeln!(program, "program[{i}]=block end").unwrap();
    }
    let main = r.var()?;
    if main >= n || !r.0.is_empty() {
        return Err("invalid program boundary".into());
    }
    // Run the entry prototype in the chunk's existing frame. An extra wrapper
    // changes getfenv levels and Luau's observable recursion limit.
    let root = format!("local proto, up = {main}, {{}}\n{body}");
    // A chunk with no child prototypes never invokes the closure factory.
    // Keep its declaration for the shared dispatcher, without a second VM.
    let child_frame = if n == 1 {
        "fail(\"invalid child prototype\")"
    } else {
        body
    };
    Ok(template
        .replace("-- FRAME_BODY", child_frame)
        .replace("-- NAMED_FRAMES", &named)
        .replace("-- ROOT_FRAME", &root)
        .replace("__PROGRAM__", &program))
}
pub fn compile(
    compiler: &std::path::Path,
    input: &str,
    optimization: &str,
    debug_names: bool,
) -> Result<String> {
    translate(&bytecode(compiler, input, optimization)?, debug_names)
}

pub fn bytecode(compiler: &std::path::Path, input: &str, optimization: &str) -> Result<Vec<u8>> {
    let result = Command::new(compiler)
        .args(["--binary", optimization, "-g1"])
        .arg(std::path::absolute(input).map_err(|e| e.to_string())?)
        .output()
        .map_err(|e| format!("{}: {e}", compiler.display()))?;
    if !result.status.success() {
        return Err(String::from_utf8_lossy(&result.stderr).into_owned());
    }
    if result.stdout.first() != Some(&14) {
        return Err("expected Luau 0.750 bytecode v14".into());
    }
    Ok(result.stdout)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bytecode_field_width() {
        let mut r = Reader(&[255, 255, 255, 255, 15, 42]);
        assert_eq!(r.var().unwrap(), u32::MAX as usize);
        assert_eq!(r.byte().unwrap(), 42);
        assert!(Reader(&[128, 128, 128, 128, 16]).var().is_err());
    }

    fn try_emit(words: &[[u8; 4]]) -> Result<String> {
        let mut bytes = vec![2, 0, 0, 0, 0, 0, words.len() as u8];
        bytes.extend_from_slice(words.as_flattened());
        bytes.extend([0; 5]); // constants, children, line, name, line info
        let mut out = String::new();
        proto(&mut Reader(&bytes), &[], &mut out)?;
        Ok(out)
    }

    fn emit(words: &[[u8; 4]]) -> String {
        try_emit(words).unwrap()
    }

    #[test]
    fn branches_skip_hints_but_never_target_auxiliary_words() {
        let code = emit(&[
            [65, 0, 0, 0], // PREPVARARGS
            [25, 0, 1, 0], // jump to FASTCALL2
            [4, 1, 5, 0],
            [74, 0, 0, 0],
            [1, 0, 0, 0],  // AUX
            [6, 0, 0, 0],  // self move
            [23, 0, 0, 0], // jump to next
            [0, 0, 0, 0],
            [22, 1, 2, 0],
        ]);
        assert!(code.contains("t[1]={23,0,3}"));
        assert!(code.contains("t[3]={20,1,1}"));
        assert!(!code.contains("t[4]"));
        let aux = [[23, 0, 1, 0], [74, 0, 0, 0], [1, 0, 0, 0], [22, 0, 1, 0]];
        assert_eq!(try_emit(&aux).unwrap_err(), "invalid branch target 3");
        let trailing = [[25, 0, 0, 0], [0, 0, 0, 0]];
        assert_eq!(try_emit(&trailing).unwrap_err(), "invalid branch target 2");
    }

    #[test]
    fn literal_branches_preserve_shared_entries_and_skip_flags() {
        let load = [3, 1, 1, 0];
        let rhs = [1, 0, 0, 0];
        let ret = [22, 1, 2, 0];
        for (op, fused) in [(27, 98), (30, 99)] {
            let jump = [op, 0, 1, 0];
            let direct = emit(&[load, jump, rhs, ret]);
            assert!(direct.contains(&format!("t[1]={{{fused},1,true,0,2}}")));
            let shared = emit(&[[25, 0, 1, 0], load, jump, rhs, ret]);
            assert!(shared.contains("t[2]={3,1,1,3}"));
            let skip = emit(&[[3, 1, 1, 2], jump, rhs, ret]);
            assert!(skip.contains("t[1]={3,1,1,3}"));
        }
    }

    #[test]
    fn short_circuit_preserves_branch_entries_and_registers() {
        let copy = [6, 1, 0, 0];
        let ret = [22, 1, 2, 0];
        for jump in [25, 26] {
            let test = [jump, 1, 1, 0];
            let code = emit(&[copy, test, [2, 1, 0, 0], ret]);
            assert!(code.contains(&format!("t[1]={{{},1,0,3}}", jump + 67)));
            let shared = emit(&[[23, 0, 1, 0], copy, test, [2, 1, 0, 0], ret]);
            assert!(shared.contains("t[2]={6,1,0}"));
            assert!(emit(&[copy, [jump, 0, 0, 0], ret]).contains("t[1]={6,1,0}"));
        }
        let invert = [50, 1, 0, 0];
        let convert = [50, 0, 1, 0];
        assert!(emit(&[invert, convert, ret]).contains("t[1]={94,1,0,0}"));
        assert!(emit(&[[23, 0, 1, 0], invert, convert, ret]).contains("t[2]={38,1,0}"));
    }

    #[test]
    fn comparisons_require_private_boolean_arms() {
        let cmp = [29, 0, 2, 0];
        let aux = [1, 0, 0, 0];
        let no = [3, 0, 0, 1];
        let yes = [3, 0, 1, 0];
        let ret = [22, 0, 2, 0];
        for op in 27..=32 {
            let code = emit(&[[op, 0, 2, 0], aux, no, yes, ret]);
            assert!(code.contains(&format!("t[1]={{{},0,0,1}}", op + 57)));
            assert!(code.contains("t[2]={20,0,1}"));
        }
        for offset in [2, 3] {
            let code = emit(&[[25, 0, offset, 0], cmp, aux, no, yes, ret]);
            assert!(code.contains("t[2]={27,0,1,4}"));
            assert!(code.contains("t[5]={20,0,1}"));
        }
    }

    #[test]
    fn backward_branch_to_hint_keeps_loop_entry() {
        let code = emit(&[[73, 0, 0, 0], [6, 0, 1, 0], [24, 0, 253, 255]]);
        assert!(code.contains("t[1]={6,0,1}"));
        assert!(code.contains("t[2]={21,1}"));
    }

    #[test]
    fn terminal_close_only_fuses_short_fixed_returns() {
        let close = [11, 0, 0, 0];
        for count in 0..=5 {
            let code = emit(&[close, [22, 1, count + 1, 0]]);
            assert!(code.contains(&format!("t[1]={{83,1,{count}}}")));
        }
        for width in [0, 7] {
            assert!(emit(&[close, [22, 1, width, 0]]).contains("t[1]={48,0}"));
        }
        let branch = emit(&[[23, 0, 1, 0], close, [22, 1, 2, 0]]);
        assert!(branch.contains("t[3]={20,1,1}"));
    }

    #[test]
    fn immediate_return_respects_branch_targets() {
        let load = [4, 1, 255, 255];
        let ret = [22, 1, 2, 0];
        assert!(emit(&[load, ret]).contains("t[1]={66,1,-1}"));
        assert!(emit(&[[23, 0, 1, 0], load, ret]).contains("t[3]={20,1,1}"));
        assert!(!emit(&[load, [22, 0, 2, 0]]).contains("{66,"));
        assert!(!emit(&[load, [22, 1, 3, 0]]).contains("{66,"));
    }

    #[test]
    fn invalid_bytecode() {
        for bytes in [
            &[14, 3, 0, 0, 1, 32][..],
            &[14, 3, 0, 0, 0, 0],
            &[13, 3],
            &[14, 3, 255, 255, 255, 255, 255],
        ] {
            assert!(translate(bytes, false).is_err())
        }
    }
    #[test]
    fn table_templates_reserve_dynamic_keys_before_clearing_nils() {
        let strings = ["\"a\"".into(), "\"b\"".into()];
        let mut bytes = vec![5, 3, 0, 3, 1, 0, 5, 2, 0, 1, 8, 2, 0];
        bytes.extend((-1i32).to_le_bytes());
        bytes.push(1);
        bytes.extend(2i32.to_le_bytes());
        let pool = constants(&mut Reader(&bytes), &strings).unwrap();
        assert_eq!(pool[3], r#"{["a"]=0,["b"]=0,}"#);
        assert_eq!(pool[4], r#"_clearTemplateKeys({["a"]=0,["b"]=0,},{"b"})"#);
    }

    #[test]
    fn vector_widths_and_alignment() {
        for tag in [7, 11] {
            let mut bytes = vec![2, tag];
            for n in [1.25f64, -4.0, 9.0, 64.0] {
                if tag == 7 {
                    bytes.extend((n as f32).to_le_bytes())
                } else {
                    bytes.extend(n.to_le_bytes())
                }
            }
            bytes.extend([1, 1]);
            assert_eq!(
                constants(&mut Reader(&bytes), &[]).unwrap(),
                ["vector.create(1.25,-4.0,9.0)", "true"]
            );
        }
    }
    #[test]
    fn userdata_cached_keys() {
        for (native, portable) in [(83, 15), (84, 16), (85, 20)] {
            let code = read_code(&[native, 1, 2, 3, 42, 1, 255, 255, 22, 0, 1, 0]).unwrap();
            assert_eq!((code[0].op, code[0].x, code[1].pc), (portable, 298, 3));
        }
    }
    #[test]
    fn binary_strings() {
        let bytes: Vec<_> = (0..=255).collect();
        assert_eq!(crate::decode(&literal(&bytes)).unwrap(), bytes);
    }
}
