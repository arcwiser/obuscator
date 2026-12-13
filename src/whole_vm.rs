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
fn constants(r: &mut Reader, strings: &[String]) -> Result<Vec<String>> {
    let mut pool = Vec::new();
    for _ in 0..r.var()? {
        let tag = r.byte()?;
        let value = match tag {
            0 => "nil".into(),
            1 => (r.byte()? != 0).to_string(),
            2 => {
                let n = f64::from_le_bytes(r.take(8)?.try_into().unwrap());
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
            3 => constant(strings, r.var()?)?.to_owned(),
            4 => {
                // The instruction also carries the full import path.
                r.word()?;
                "nil".into()
            }
            5 | 8 => {
                let mut t = String::from("{");
                for _ in 0..r.var()? {
                    let key = constant(&pool, r.var()?)?;
                    if tag == 8 {
                        let index = r.word()? as i32;
                        if index >= 0 {
                            write!(t, "[{key}]={},", constant(&pool, index as usize)?).unwrap()
                        }
                    }
                }
                t.push('}');
                t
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
        let x = if matches!(op, 7 | 8 | 12 | 15 | 16 | 20 | 27..=32 | 53 | 55 | 58 | 60 | 66 | 74 | 75 | 77..=80 | 87)
        {
            words.word()? as usize
        } else {
            0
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
fn proto(r: &mut Reader, strings: &[String], out: &mut String) -> Result<()> {
    let params = r.take(5)?[1];
    r.block()?; // type information
    let size = r.var()?;
    let code = r.take(size * 4)?;
    let pool = constants(r, strings)?;
    let children = (0..r.var()?).map(|_| r.var()).collect::<Result<Vec<_>>>()?;
    write!(out, "{{[0]={params},").unwrap();
    let instructions = read_code(code)?;
    let targets: std::collections::HashSet<_> =
        instructions.iter().filter_map(|i| i.branch).collect();
    let mut pcs = std::collections::HashMap::new();
    let mut groups = Vec::new();
    let mut index = 0;
    while index < instructions.len() {
        let i = &instructions[index];
        pcs.insert(i.pc, groups.len() + 1);
        let start = index;
        index += 1;
        if i.op == 19 || i.op == 64 {
            while index < instructions.len() && instructions[index].op == 70 {
                index += 1;
            }
        } else if matches!(i.op, 21 | 87)
            && i.c == 0
            && let Some(next) = instructions.get(index)
            && matches!(next.op, 21 | 87)
            && next.b == 0
            && next.c != 0
            && matches!(i.a.checked_sub(next.a), Some(1 | 2))
            && !targets.contains(&next.pc)
        {
            // The consumer takes every producer result, possibly after one
            // fixed argument. Forward on the host stack, including nil holes.
            index += 1;
        } else if i.op == 5
            && let Some(next) = instructions.get(index)
            && !targets.contains(&next.pc)
            && matches!(next.op, 33..=38)
            && (next.b == i.a || next.c == i.a)
        {
            index += 1;
        }
        groups.push(&instructions[start..index]);
    }
    for group in groups {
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
        let target = match branch {
            Some(dest) => *pcs
                .get(&dest)
                .ok_or_else(|| format!("invalid branch target {dest}"))?,
            None => 0,
        };
        let k = |i| constant(&pool, i);
        let args = match op {
            21 | 87 if group.len() == 2 => {
                let consumer = &group[1];
                format!("58,{a},{},{},{}", b as i16 - 1, consumer.a, consumer.c - 1)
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
                let mut args = format!("56,{a},{child}");
                for capture in &group[1..] {
                    if capture.a > 2 {
                        return Err("invalid capture".into());
                    }
                    write!(args, ",{}", capture.a as u16 * 256 + capture.b as u16).unwrap();
                }
                args
            }
            21 | 87 if (1..=4).contains(&b) && (1..=2).contains(&c) => {
                format!("57,{a},{},{}", b - 1, c - 1)
            }
            // FASTCALL hints always have a portable call sequence following them.
            0 | 60 | 65 | 68 | 73..=75 | 89 => "1".into(),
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
            39..=44 | 47 | 48 | 82 => format!("60,{a},{b},{op},{}", k(c as usize)?),
            71 | 72 => format!("61,{a},{c},{op},{}", k(b as usize)?),
            77..=80 => {
                let value = match op {
                    77 => "nil",
                    78 if x & 1 == 0 => "false",
                    78 => "true",
                    _ => k(x & 0xffffff)?,
                };
                format!("62,{a},{target},{},{value}", x >> 31)
            }
            2 => format!("2,{a}"),
            3 => format!("3,{a},{b},{target}"),
            4 => format!("4,{a},{d}"),
            5 | 66 => format!("5,{a},{}", k(if op == 5 { d as usize } else { x })?),
            6 => format!("6,{a},{b}"),
            7 | 8 => format!("{op},{a},{}", k(x)?),
            9 | 10 => format!("{},{a},{b}", op + 36),
            11 => format!("48,{a}"),
            13 | 14 => format!("{},{a},{b},{c}", op - 4),
            15 | 16 | 20 => format!("{},{a},{b},{}", if op == 20 { 41 } else { op - 4 }, k(x)?),
            17 | 18 => format!("{},{a},{b},{}", op - 4, c as u16 + 1),
            21 | 87 => format!("18,{a},{},{}", b as i16 - 1, c as i16 - 1),
            22 => format!("20,{a},{}", b as i16 - 1),
            23 | 24 => format!("21,{target}"),
            25 | 26 => format!("{},{a},{target}", op - 2),
            27..=32 => format!(
                "{},{a},{x},{target}",
                [25, 28, 27, 26, 30, 29][(op - 27) as usize]
            ),
            33..=38 => format!("{},{a},{b},{c}", op - 2),
            45 | 46 => format!("{},{a},{b},{c}", op + 8),
            49 => format!("37,{a},{b},{c}"),
            50..=52 => format!("{},{a},{b}", op - 12),
            53 => format!("15,{a},{x}"),
            54 => format!("44,{a},{}", k(d as usize)?),
            55 => format!("16,{a},{b},{},{x}", c as i16 - 1),
            56 | 57 => format!("{},{a},{target}", op - 14),
            58 => format!("51,{a},{target},{}", x & 255),
            59 | 61 | 76 => format!("50,{a},{target}"),
            63 => format!("49,{a},{}", b as i16 - 1),
            67 => format!("21,{target}"),
            81 => format!("52,{a},{b},{c}"),
            _ => return Err(format!("unsupported opcode {op} at word {pc}")),
        };
        write!(out, "{{{args}}},").unwrap();
    }
    out.push_str("},\n");
    Ok(())
}

fn translate(data: &[u8]) -> Result<String> {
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
    let mut program = String::from("{\n");
    for i in 0..n {
        write!(program, "[{i}]=").unwrap();
        proto(&mut Reader(r.block()?), &strings, &mut program)
            .map_err(|e| format!("function {i}: {e}"))?;
    }
    program.push('}');
    let main = r.var()?;
    if main >= n || !r.0.is_empty() {
        return Err("invalid program boundary".into());
    }
    Ok(include_str!("../runtime/whole_vm.luau")
        .replace("__MAIN__", &main.to_string())
        .replace("__PROGRAM__", &program))
}
pub fn compile(compiler: &str, input: &str, optimization: &str) -> Result<String> {
    let result = Command::new(compiler)
        .args(["--binary", optimization, "-g0"])
        .arg(std::path::absolute(input).map_err(|e| e.to_string())?)
        .output()
        .map_err(|e| format!("{compiler}: {e}"))?;
    if !result.status.success() {
        return Err(String::from_utf8_lossy(&result.stderr).into_owned());
    }
    translate(&result.stdout)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_bytecode() {
        for bytes in [
            &[14, 3, 0, 0, 1, 32][..],
            &[14, 3, 0, 0, 0, 0],
            &[13, 3],
            &[14, 3, 255, 255, 255, 255, 255],
        ] {
            assert!(translate(bytes).is_err())
        }
    }
    #[test]
    fn binary_strings() {
        let bytes: Vec<_> = (0..=255).collect();
        assert_eq!(crate::decode(&literal(&bytes)).unwrap(), bytes);
    }
}
