use std::{collections::HashMap, process::Command};

#[derive(Default)]
struct Proto {
    instructions: Vec<Instruction>,
    labels: HashMap<String, usize>,
    children: Vec<usize>,
    params: usize,
}
struct Instruction {
    op: String,
    args: Vec<String>,
    annotation: Option<String>,
}

const OPS: &[&str] = &[
    "NOP",
    "LOADNIL",
    "LOADB",
    "LOADN",
    "LOADK",
    "MOVE",
    "GETGLOBAL",
    "SETGLOBAL",
    "GETTABLE",
    "SETTABLE",
    "GETTABLEKS",
    "SETTABLEKS",
    "GETTABLEN",
    "SETTABLEN",
    "NEWTABLE",
    "SETLIST",
    "NEWCLOSURE",
    "CALL",
    "CALLFB",
    "RETURN",
    "JUMP",
    "JUMPBACK",
    "JUMPIF",
    "JUMPIFNOT",
    "JUMPIFEQ",
    "JUMPIFNOTEQ",
    "JUMPIFLT",
    "JUMPIFLE",
    "JUMPIFNOTLT",
    "JUMPIFNOTLE",
    "ADD",
    "SUB",
    "MUL",
    "DIV",
    "MOD",
    "POW",
    "CONCAT",
    "NOT",
    "MINUS",
    "LENGTH",
    "NAMECALL",
    "FORNPREP",
    "FORNLOOP",
    "DUPTABLE",
    "GETUPVAL",
    "SETUPVAL",
    "CAPTURE",
    "CLOSEUPVALS",
    "GETVARARGS",
    "FORGPREP",
    "FORGLOOP",
];

fn parse(text: &str) -> Result<Vec<Proto>, String> {
    let mut protos: Vec<Proto> = Vec::new();
    let mut current = None;
    for raw in text.lines() {
        let mut line = raw.trim();
        if line.starts_with("Function ") {
            let index: usize = line["Function ".len()..]
                .split_whitespace()
                .next()
                .ok_or("invalid function header")?
                .parse()
                .map_err(|_| "invalid function index")?;
            if index != protos.len() {
                return Err("nonsequential function indices".into());
            }
            protos.push(Proto::default());
            current = Some(index);
            continue;
        }
        if line.is_empty() || line.starts_with("REMARK ") {
            continue;
        }
        let Some(id) = current else { continue };
        if line.starts_with("local ") {
            if line.contains("start pc 0 ") {
                protos[id].params += 1;
            }
            continue;
        }
        if line.bytes().next().is_some_and(|c| c.is_ascii_digit()) && line.contains(':') {
            continue;
        }
        if let Some((label, rest)) = line.split_once(':') {
            if label.starts_with('L') && label[1..].bytes().all(|c| c.is_ascii_digit()) {
                let target = protos[id].instructions.len();
                protos[id].labels.insert(label.to_string(), target);
                line = rest.trim();
                if line.is_empty() {
                    continue;
                }
            }
        }
        let (head, annotation) = if let Some(start) = line.find(" [") {
            (
                &line[..start],
                Some(line[start + 2..].trim_end_matches(']').to_string()),
            )
        } else {
            (line, None)
        };
        let mut words = head.split_whitespace();
        let op = words.next().ok_or("empty instruction")?.to_string();
        if !OPS.contains(&op.as_str()) {
            return Err(format!("whole VM does not yet support opcode {op}"));
        }
        protos[id].instructions.push(Instruction {
            op,
            args: words.map(str::to_string).collect(),
            annotation,
        });
    }
    if protos.is_empty() {
        return Err("compiler produced no functions".into());
    }
    let mut stack = Vec::new();
    for id in 0..protos.len() {
        let count = protos[id]
            .instructions
            .iter()
            .filter(|x| x.op == "NEWCLOSURE")
            .map(|x| {
                x.args
                    .get(1)
                    .and_then(|v| number(v, 'P').ok())
                    .unwrap_or(-1)
                    + 1
            })
            .max()
            .unwrap_or(0) as usize;
        if count > stack.len() {
            return Err("invalid prototype tree".into());
        }
        protos[id].children = stack.split_off(stack.len() - count);
        stack.push(id);
    }
    if stack.len() != 1 {
        return Err("compiler prototype tree is ambiguous".into());
    }
    Ok(protos)
}

fn number(arg: &str, prefix: char) -> Result<i64, String> {
    let value = arg
        .strip_prefix(prefix)
        .ok_or_else(|| format!("expected {prefix} operand: {arg}"))?;
    value.parse().map_err(|_| format!("invalid operand: {arg}"))
}
fn integer(arg: &str) -> Result<i64, String> {
    arg.parse()
        .map_err(|_| format!("invalid integer operand: {arg}"))
}
fn label(proto: &Proto, arg: &str) -> Result<i64, String> {
    proto
        .labels
        .get(arg)
        .map(|x| *x as i64 + 1)
        .ok_or_else(|| format!("unknown jump label: {arg}"))
}
fn quoted_bytes(bytes: &[u8]) -> String {
    let mut result = String::from("\"");
    for byte in bytes {
        result.push_str(&format!("\\{:03}", byte));
    }
    result.push('"');
    result
}
fn annotation_value(inst: &Instruction) -> Result<String, String> {
    let annotation = inst
        .annotation
        .as_ref()
        .ok_or_else(|| format!("{} missing constant annotation", inst.op))?;
    if annotation.starts_with('\'') {
        Ok(quoted_bytes(&super::decode(annotation)?))
    } else if annotation == "nil" || annotation == "true" || annotation == "false" {
        Ok(annotation.clone())
    } else {
        let _: f64 = annotation
            .parse()
            .map_err(|_| format!("unsupported constant: {annotation}"))?;
        Ok(annotation.clone())
    }
}
fn emit_instruction(proto: &Proto, index: usize, inst: &Instruction) -> Result<String, String> {
    let code = OPS.iter().position(|x| *x == inst.op).unwrap() + 1;
    let arg = |i: usize| -> Result<&str, String> {
        inst.args
            .get(i)
            .map(String::as_str)
            .ok_or_else(|| format!("{} missing operand {i}", inst.op))
    };
    let reg = |i| number(arg(i)?, 'R');
    let int = |i| integer(arg(i)?);
    let mut operands = Vec::new();
    match inst.op.as_str() {
        "NOP" => {}
        "LOADNIL" => operands.push(reg(0)?.to_string()),
        "LOADB" => {
            operands.push(reg(0)?.to_string());
            operands.push(int(1)?.to_string());
            let skip = inst
                .args
                .get(2)
                .map(|x| integer(x))
                .transpose()?
                .unwrap_or(0);
            operands.push((index as i64 + 2 + skip).to_string());
        }
        "LOADN" => {
            operands.push(reg(0)?.to_string());
            operands.push(int(1)?.to_string());
        }
        "LOADK" | "GETGLOBAL" | "SETGLOBAL" => {
            operands.push(reg(0)?.to_string());
            operands.push(annotation_value(inst)?);
        }
        "GETTABLEKS" | "SETTABLEKS" | "NAMECALL" => {
            operands.push(reg(0)?.to_string());
            operands.push(reg(1)?.to_string());
            operands.push(annotation_value(inst)?);
        }
        "MOVE" | "NOT" | "MINUS" | "LENGTH" => {
            operands.push(reg(0)?.to_string());
            operands.push(reg(1)?.to_string());
        }
        "GETTABLE" | "SETTABLE" | "ADD" | "SUB" | "MUL" | "DIV" | "MOD" | "POW" | "CONCAT" => {
            operands.push(reg(0)?.to_string());
            operands.push(reg(1)?.to_string());
            operands.push(reg(2)?.to_string());
        }
        "GETTABLEN" | "SETTABLEN" => {
            operands.push(reg(0)?.to_string());
            operands.push(reg(1)?.to_string());
            operands.push(int(2)?.to_string());
        }
        "NEWTABLE" | "DUPTABLE" => operands.push(reg(0)?.to_string()),
        "SETLIST" => {
            operands.push(reg(0)?.to_string());
            operands.push(reg(1)?.to_string());
            operands.push(int(2)?.to_string());
            operands.push(annotation_value(inst)?);
        }
        "NEWCLOSURE" => {
            let child = number(arg(1)?, 'P')? as usize;
            operands.push(reg(0)?.to_string());
            operands.push(
                proto
                    .children
                    .get(child)
                    .ok_or("invalid child prototype")?
                    .to_string(),
            );
        }
        "CALL" | "CALLFB" => {
            operands.push(reg(0)?.to_string());
            operands.push(int(1)?.to_string());
            operands.push(int(2)?.to_string());
        }
        "RETURN" => {
            operands.push(reg(0)?.to_string());
            operands.push(int(1)?.to_string());
        }
        "JUMP" | "JUMPBACK" => operands.push(label(proto, arg(0)?)?.to_string()),
        "JUMPIF" | "JUMPIFNOT" => {
            operands.push(reg(0)?.to_string());
            operands.push(label(proto, arg(1)?)?.to_string());
        }
        "JUMPIFEQ" | "JUMPIFNOTEQ" | "JUMPIFLT" | "JUMPIFLE" | "JUMPIFNOTLT" | "JUMPIFNOTLE" => {
            operands.push(reg(0)?.to_string());
            operands.push(reg(1)?.to_string());
            operands.push(label(proto, arg(2)?)?.to_string());
        }
        "FORNPREP" | "FORNLOOP" => {
            operands.push(reg(0)?.to_string());
            operands.push(label(proto, arg(1)?)?.to_string());
        }
        "GETUPVAL" | "SETUPVAL" => {
            operands.push(reg(0)?.to_string());
            operands.push(number(arg(1)?, 'U')?.to_string());
        }
        "CAPTURE" => {
            let kind = match arg(0)? {
                "VAL" => 1,
                "REF" => 2,
                "UPVAL" => 3,
                other => return Err(format!("unknown capture kind: {other}")),
            };
            let source = if kind == 3 {
                number(arg(1)?, 'U')?
            } else {
                reg(1)?
            };
            operands.push(kind.to_string());
            operands.push(source.to_string());
        }
        "CLOSEUPVALS" => operands.push(reg(0)?.to_string()),
        "GETVARARGS" => {
            operands.push(reg(0)?.to_string());
            operands.push(int(1)?.to_string());
        }
        "FORGPREP" => {
            operands.push(reg(0)?.to_string());
            operands.push(label(proto, arg(1)?)?.to_string());
        }
        "FORGLOOP" => {
            operands.push(reg(0)?.to_string());
            operands.push(label(proto, arg(1)?)?.to_string());
            operands.push(int(2)?.to_string());
        }
        other => return Err(format!("unimplemented opcode: {other}")),
    }
    Ok(format!("{{{code},{}}}", operands.join(",")))
}
fn emit_program(protos: &[Proto]) -> Result<String, String> {
    let mut result = String::from("{\n");
    for (id, proto) in protos.iter().enumerate() {
        result.push_str(&format!("[{id}]={{[0]={},", proto.params));
        for (index, inst) in proto.instructions.iter().enumerate() {
            result.push_str(&emit_instruction(proto, index, inst)?);
            result.push(',');
        }
        result.push_str("},\n");
    }
    result.push('}');
    Ok(result)
}

pub fn compile(compiler: &str, input: &str) -> Result<String, String> {
    let result = Command::new(compiler)
        .arg("--text")
        .arg("-O0")
        .arg("-g2")
        .arg(input)
        .output()
        .map_err(|e| format!("cannot start Luau compiler {compiler}: {e}"))?;
    if !result.status.success() {
        return Err(format!(
            "Luau compiler failed: {}",
            String::from_utf8_lossy(&result.stderr)
        ));
    }
    let text = compiler_text(&result.stdout);
    let protos = parse(&text)?;
    let program = emit_program(&protos)?;
    let mut runtime = include_str!("../runtime/whole_vm.luau").replace("__PROGRAM__", &program);
    runtime = runtime.replace("__MAIN__", &(protos.len() - 1).to_string());
    Ok(runtime)
}

fn compiler_text(bytes: &[u8]) -> String {
    let mut output = String::new();
    let mut remaining = bytes;
    while !remaining.is_empty() {
        match std::str::from_utf8(remaining) {
            Ok(valid) => {
                output.push_str(valid);
                break;
            }
            Err(error) => {
                let valid = error.valid_up_to();
                output.push_str(std::str::from_utf8(&remaining[..valid]).unwrap());
                let bad = error.error_len().unwrap_or(remaining.len() - valid);
                for byte in &remaining[valid..valid + bad] {
                    output.push_str(&format!("\\x{byte:02X}"));
                }
                remaining = &remaining[valid + bad..];
            }
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_labels_and_constants() {
        let source = "Function 0 (??):\nLOADK R0 K0 ['hi there']\nJUMP L0\nL0: RETURN R0 1\n";
        let protos = parse(source).unwrap();
        let output = emit_program(&protos).unwrap();
        assert!(output.contains("\\104\\105")); // constant bytes
        assert!(output.contains("{21,3}")); // jump to third instruction
    }
    #[test]
    fn rejects_unknown_opcode() {
        assert!(parse("Function 0 (??):\nUNSUPPORTED R0\n").is_err());
    }
}
