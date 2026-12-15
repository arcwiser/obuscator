use std::{fs, io::Write, path::Path, process::Command};

pub fn parse(source: &str, label: &str) -> Result<full_moon::ast::Ast, String> {
    full_moon::parse(source).map_err(|errors| {
        let first = &errors[0];
        let (pos, _) = first.range();
        format!(
            "{label}:{}:{}: Luau syntax error: {}",
            pos.line(),
            pos.character(),
            first.error_message()
        )
    })
}

fn validate(source: &str, path: &Path, label: &str, compiler: Option<&Path>) -> Result<(), String> {
    // Parse Luau grammar, including if-expressions and elseif chains.
    // Counting then/end tokens would reject both forms.
    parse(source, label)?;
    if let Some(exe) = compiler {
        let file = std::path::absolute(path).map_err(|e| e.to_string())?;
        let result = Command::new(exe)
            .arg("--null")
            .arg(&file)
            .output()
            .map_err(|e| format!("cannot run {}: {e}", exe.display()))?;
        if !result.status.success() {
            let diagnostic = String::from_utf8_lossy(&result.stderr);
            return Err(format!(
                "{label}: Luau compile check failed ({}): {}",
                result.status,
                diagnostic.trim()
            ));
        }
    }
    Ok(())
}

pub fn check(path: &Path, compiler: Option<&Path>) -> Result<(), String> {
    let source = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    validate(&source, path, &path.display().to_string(), compiler)
}

pub fn publish(path: &Path, source: &str, compiler: Option<&Path>) -> Result<(), String> {
    stage(path, source, |actual, staged| {
        validate(
            actual,
            staged,
            &format!("generated output {}", path.display()),
            compiler,
        )
    })
}

pub fn publish_numbers(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::fmt::Write;
    let mut numbers = String::with_capacity(bytes.len() * 4);
    for (i, b) in bytes.iter().enumerate() {
        if i != 0 {
            numbers.push(',');
        }
        write!(numbers, "{b}").unwrap();
    }
    stage(path, &numbers, |actual, _| {
        if !actual
            .split(',')
            .map(|s| s.parse::<u8>().ok())
            .eq(bytes.iter().copied().map(Some))
        {
            return Err("numeric bytecode did not round-trip".into());
        }
        Ok(())
    })
}

fn stage(
    path: &Path,
    source: &str,
    check: impl FnOnce(&str, &Path) -> Result<(), String>,
) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let io_error = |e: std::io::Error| format!("{}: {e}", path.display());
    // Stage beside the destination so a successful rename stays on one volume.
    let mut staged = tempfile::Builder::new()
        .suffix(".luau")
        .tempfile_in(parent)
        .map_err(io_error)?;
    staged.write_all(source.as_bytes()).map_err(io_error)?;
    staged.flush().map_err(io_error)?;
    let actual = fs::read_to_string(staged.path()).map_err(io_error)?;
    if actual != source {
        return Err(format!(
            "{}: staged output differs from generated script",
            path.display()
        ));
    }
    check(&actual, staged.path())?;
    staged.persist(path).map_err(|e| io_error(e.error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_export_preserves_every_byte_and_rejects_empty_output() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("program.inc");
        publish_numbers(&path, &[14, 0, 128, 255]).unwrap();
        assert!(publish_numbers(&path, &[]).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "14,0,128,255");
    }

    #[test]
    fn accepts_luau_conditionals_and_ignores_keywords_in_text() {
        let source = r#"local x = if true then "then" else "end"
            if x then print([=[if then]=]) elseif false then print(x) end -- then"#;
        parse(source, "fixture").unwrap();
    }

    #[test]
    fn rejects_truncation_without_replacing_existing_output() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("result.luau");
        fs::write(&path, "return 1").unwrap();
        let error = publish(&path, "if true then\nprint(1)\n", None).unwrap_err();
        assert!(error.contains("Luau syntax error"), "{error}");
        assert_eq!(fs::read_to_string(&path).unwrap(), "return 1");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        publish(&path, "return 2", None).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), "return 2");
    }
}
