use crate::cli::CliError;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Net,
    Os,
    Browser,
    Embedded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub statements: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    Let { name: String, expr: Expr },
    Assign { name: String, expr: Expr },
    Shout(Expr),
    If {
        cond: Expr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
    },
    LoopCount { count: Expr, body: Vec<Stmt> },
    LoopForever(Vec<Stmt>),
    ExprStmt(Expr),
    Return(Option<Expr>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Int(i64),
    Str(String),
    Bool(bool),
    Ident(String),
    Binary {
        left: Box<Expr>,
        op: String,
        right: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    Field {
        target: Box<Expr>,
        name: String,
    },
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
    },
}

pub fn validate_target(target: &str) -> Result<Target, CliError> {
    match target {
        "net" => Ok(Target::Net),
        "os" => Ok(Target::Os),
        "browser" => Ok(Target::Browser),
        "embedded" => Ok(Target::Embedded),
        _ => Err(CliError::UnknownTarget(target.to_string())),
    }
}

pub fn validate_arch(arch: &str) -> Result<(), CliError> {
    match arch {
        "x86_64" | "arm" | "arm64" | "riscv32" | "riscv64" | "mips" | "xtensa" => Ok(()),
        _ => Err(CliError::UnknownArch(arch.to_string())),
    }
}

pub fn validate_chip(chip: Option<&str>) -> Result<(), CliError> {
    match chip {
        None => Ok(()),
        Some("esp32" | "esp32s3" | "esp32c3" | "rp2040" | "stm32f103") => Ok(()),
        Some(other) => Err(CliError::UnknownChip(other.to_string())),
    }
}

pub fn compile(
    file: &str,
    target_str: &str,
    arch: &str,
    chip: Option<&str>,
    output: Option<&str>,
) -> Result<PathBuf, String> {
    let target = validate_target(target_str).map_err(|e| e.to_string())?;
    validate_arch(arch).map_err(|e| e.to_string())?;
    validate_chip(chip).map_err(|e| e.to_string())?;

    let source = fs::read_to_string(file).map_err(|e| format!("read {file}: {e}"))?;
    let program = parse_program(&source)?;

    let out_dir = Path::new("build");
    fs::create_dir_all(out_dir).map_err(|e| format!("mkdir build: {e}"))?;

    let stem = Path::new(file)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("app");

    match target {
        Target::Browser => {
            let out_path = output
                .map(PathBuf::from)
                .unwrap_or_else(|| out_dir.join(format!("{stem}.js")));
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let js = emit_js(&program);
            fs::write(&out_path, js).map_err(|e| format!("write {}: {e}", out_path.display()))?;
            Ok(out_path)
        }
        Target::Net | Target::Os | Target::Embedded => {
            let c_path = out_dir.join(format!("{stem}_{target_str}.c"));
            let c_code = emit_c(&program, target, arch, chip);
            fs::write(&c_path, c_code).map_err(|e| format!("write {}: {e}", c_path.display()))?;

            let default_ext = match target {
                Target::Embedded | Target::Os => "bin",
                _ => "out",
            };
            let out_path = output
                .map(PathBuf::from)
                .unwrap_or_else(|| out_dir.join(format!("{stem}.{default_ext}")));
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }

            let clang_bin = find_clang(arch);
            let mut cmd = Command::new(&clang_bin);
            cmd.arg("-O2").arg(&c_path);

            match target {
                Target::Net => {
                    cmd.arg("-DCONET_TARGET_NET=1");
                    if has_libcurl() {
                        cmd.arg("-DCONET_HAS_CURL=1").arg("-lcurl");
                    }
                    cmd.arg("-o").arg(&out_path);
                }
                Target::Os => {
                    cmd.arg("-DCONET_TARGET_OS=1");
                    if arch != "x86_64" {
                        cmd.arg("-ffreestanding").arg("-nostdlib");
                    }
                    cmd.arg("-o").arg(&out_path);
                }
                Target::Embedded => {
                    cmd.arg("-DCONET_TARGET_EMBEDDED=1")
                        .arg("-ffreestanding")
                        .arg("-nostdlib");
                    if let Some(c) = chip {
                        cmd.arg(format!("-DCONET_CHIP_{}={}", c.to_uppercase(), 1));
                    }
                    cmd.arg("-o").arg(&out_path);
                }
                Target::Browser => unreachable!(),
            }

            let status = cmd
                .status()
                .map_err(|e| format!("failed to run {clang_bin}: {e}"))?;
            if !status.success() {
                return Err(format!("{clang_bin} exited with status {status}"));
            }
            Ok(out_path)
        }
    }
}

pub fn run(
    file: &str,
    target_str: &str,
    arch: &str,
    chip: Option<&str>,
) -> Result<(), String> {
    let target = validate_target(target_str).map_err(|e| e.to_string())?;
    let artifact = compile(file, target_str, arch, chip, None)?;

    match target {
        Target::Browser => {
            let status = Command::new("node")
                .arg(&artifact)
                .status()
                .map_err(|e| format!("failed to run node: {e}"))?;
            if !status.success() {
                return Err(format!("node exited with status {status}"));
            }
            Ok(())
        }
        Target::Net => {
            let status = Command::new(&artifact)
                .status()
                .map_err(|e| format!("failed to run {}: {e}", artifact.display()))?;
            if !status.success() {
                return Err(format!("binary exited with status {status}"));
            }
            Ok(())
        }
        Target::Os => {
            if arch == "x86_64" {
                let status = Command::new(&artifact)
                    .status()
                    .map_err(|e| format!("failed to run {}: {e}", artifact.display()))?;
                if !status.success() {
                    return Err(format!("os binary exited with status {status}"));
                }
                return Ok(());
            }
            Err(format!(
                "built {} for arch={arch}; run it in qemu-system-{arch}",
                artifact.display()
            ))
        }
        Target::Embedded => Err(format!(
            "built {} for chip={}; flash it with esptool/probe-rs",
            artifact.display(),
            chip.unwrap_or("generic")
        )),
    }
}

fn find_clang(arch: &str) -> String {
    let triple_candidate = match arch {
        "arm" => "arm-none-eabi-gcc",
        "arm64" => "aarch64-linux-gnu-gcc",
        "riscv32" => "riscv32-unknown-elf-gcc",
        "riscv64" => "riscv64-linux-gnu-gcc",
        "mips" => "mips-linux-gnu-gcc",
        _ => "clang",
    };
    if Command::new(triple_candidate)
        .arg("--version")
        .output()
        .is_ok()
    {
        return triple_candidate.to_string();
    }
    "clang".to_string()
}

fn has_libcurl() -> bool {
    Command::new("pkg-config")
        .args(["--exists", "libcurl"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn parse_program(src: &str) -> Result<Program, String> {
    let mut lines = Vec::new();
    let mut in_main = false;
    let mut brace_depth = 0usize;

    for raw in src.lines() {
        let line = raw.split("//").next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if !in_main {
            if line.starts_with("fn main(") {
                in_main = true;
                brace_depth = line.matches('{').count().saturating_sub(line.matches('}').count());
            }
            continue;
        }
        lines.push(line.to_string());
        brace_depth = (brace_depth + line.matches('{').count()).saturating_sub(line.matches('}').count());
        if brace_depth == 0 {
            if let Some(last) = lines.last_mut() {
                if let Some(idx) = last.rfind('}') {
                    last.truncate(idx);
                }
            }
            break;
        }
    }

    let body = lines.join("\n");
    let mut p = ParserState::new(&body);
    let statements = p.parse_block()?;
    Ok(Program { statements })
}

struct ParserState<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> ParserState<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.src.len() {
            let b = self.src.as_bytes()[self.pos];
            if b.is_ascii_whitespace() || b == b';' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek_str(&self, s: &str) -> bool {
        self.src[self.pos..].starts_with(s)
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        let mut out = Vec::new();
        loop {
            self.skip_ws();
            if self.pos >= self.src.len() || self.peek_str("}") {
                break;
            }
            out.push(self.parse_stmt()?);
        }
        Ok(out)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        self.skip_ws();
        if self.keyword("let") {
            let first = self.parse_ident()?;
            self.skip_ws();
            let name = if self.peek_str("=") {
                first
            } else {
                self.parse_ident()?
            };
            self.expect_char('=')?;
            let expr = self.parse_expr()?;
            self.consume_semicolon();
            return Ok(Stmt::Let { name, expr });
        }
        if self.keyword("shout") {
            self.expect_char('(')?;
            let expr = self.parse_expr()?;
            self.expect_char(')')?;
            self.consume_semicolon();
            return Ok(Stmt::Shout(expr));
        }
        if self.keyword("return") {
            self.skip_ws();
            let expr = if self.peek_str(";") || self.peek_str("}") || self.pos >= self.src.len() {
                None
            } else {
                Some(self.parse_expr()?)
            };
            self.consume_semicolon();
            return Ok(Stmt::Return(expr));
        }
        if self.keyword("if") {
            let cond = self.parse_expr()?;
            let then_body = self.parse_braced_block()?;
            self.skip_ws();
            let else_body = if self.keyword("else") {
                self.parse_braced_block()?
            } else {
                Vec::new()
            };
            return Ok(Stmt::If {
                cond,
                then_body,
                else_body,
            });
        }
        if self.keyword("loop") {
            self.skip_ws();
            if self.peek_str("{") {
                let body = self.parse_braced_block()?;
                return Ok(Stmt::LoopForever(body));
            }
            let count = self.parse_expr()?;
            let body = self.parse_braced_block()?;
            return Ok(Stmt::LoopCount { count, body });
        }

        let expr = self.parse_expr()?;
        self.skip_ws();
        if self.peek_str("=") && !self.peek_str("==") {
            self.pos += 1;
            let rhs = self.parse_expr()?;
            self.consume_semicolon();
            if let Expr::Ident(name) = expr {
                return Ok(Stmt::Assign { name, expr: rhs });
            }
            return Ok(Stmt::ExprStmt(Expr::Binary {
                left: Box::new(expr),
                op: "=".to_string(),
                right: Box::new(rhs),
            }));
        }
        self.consume_semicolon();
        Ok(Stmt::ExprStmt(expr))
    }

    fn parse_braced_block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect_char('{')?;
        let stmts = self.parse_block()?;
        self.expect_char('}')?;
        Ok(stmts)
    }

    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_cmp()
    }

    fn parse_cmp(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_add()?;
        loop {
            self.skip_ws();
            let op = if self.peek_str("==") || self.peek_str("!=") || self.peek_str("<=") || self.peek_str(">=") {
                let s = &self.src[self.pos..self.pos + 2];
                self.pos += 2;
                s
            } else if self.peek_str("<") || self.peek_str(">") {
                let s = &self.src[self.pos..self.pos + 1];
                self.pos += 1;
                s
            } else {
                break;
            };
            let right = self.parse_add()?;
            left = Expr::Binary {
                left: Box::new(left),
                op: op.to_string(),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_add(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_postfix()?;
        loop {
            self.skip_ws();
            let op = if self.peek_str("+") || self.peek_str("-") {
                let s = &self.src[self.pos..self.pos + 1];
                self.pos += 1;
                s
            } else {
                break;
            };
            let right = self.parse_postfix()?;
            left = Expr::Binary {
                left: Box::new(left),
                op: op.to_string(),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_primary()?;
        loop {
            self.skip_ws();
            if self.peek_str(".") {
                self.pos += 1;
                let name = self.parse_ident()?;
                expr = Expr::Field {
                    target: Box::new(expr),
                    name,
                };
            } else if self.peek_str("(") {
                self.pos += 1;
                let mut args = Vec::new();
                loop {
                    self.skip_ws();
                    if self.peek_str(")") {
                        self.pos += 1;
                        break;
                    }
                    args.push(self.parse_expr()?);
                    self.skip_ws();
                    if self.peek_str(",") {
                        self.pos += 1;
                    }
                }
                expr = Expr::Call {
                    callee: Box::new(expr),
                    args,
                };
            } else if self.peek_str("[") {
                self.pos += 1;
                let idx = self.parse_expr()?;
                self.expect_char(']')?;
                expr = Expr::Index {
                    target: Box::new(expr),
                    index: Box::new(idx),
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        self.skip_ws();
        if self.pos >= self.src.len() {
            return Err("unexpected end of input".to_string());
        }
        let b = self.src.as_bytes()[self.pos];
        if b == b'"' {
            self.pos += 1;
            let start = self.pos;
            while self.pos < self.src.len() && self.src.as_bytes()[self.pos] != b'"' {
                if self.src.as_bytes()[self.pos] == b'\\' {
                    self.pos += 2;
                } else {
                    self.pos += 1;
                }
            }
            let s = self.src[start..self.pos].to_string();
            if self.pos < self.src.len() {
                self.pos += 1;
            }
            return Ok(Expr::Str(s));
        }
        if b.is_ascii_digit() {
            let start = self.pos;
            if self.peek_str("0x") || self.peek_str("0X") {
                self.pos += 2;
                while self.pos < self.src.len() && self.src.as_bytes()[self.pos].is_ascii_hexdigit() {
                    self.pos += 1;
                }
                let val = i64::from_str_radix(&self.src[start + 2..self.pos], 16).unwrap_or(0);
                return Ok(Expr::Int(val));
            }
            while self.pos < self.src.len() && self.src.as_bytes()[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
            let val = self.src[start..self.pos].parse::<i64>().unwrap_or(0);
            return Ok(Expr::Int(val));
        }
        let ident = self.parse_ident()?;
        match ident.as_str() {
            "true" => Ok(Expr::Bool(true)),
            "false" => Ok(Expr::Bool(false)),
            _ => Ok(Expr::Ident(ident)),
        }
    }

    fn parse_ident(&mut self) -> Result<String, String> {
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.src.len() {
            let b = self.src.as_bytes()[self.pos];
            if b.is_ascii_alphanumeric() || b == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        if start == self.pos {
            return Err(format!("expected identifier at {}", self.pos));
        }
        Ok(self.src[start..self.pos].to_string())
    }

    fn keyword(&mut self, kw: &str) -> bool {
        self.skip_ws();
        if !self.src[self.pos..].starts_with(kw) {
            return false;
        }
        let after = self.pos + kw.len();
        if after < self.src.len() {
            let b = self.src.as_bytes()[after];
            if b.is_ascii_alphanumeric() || b == b'_' {
                return false;
            }
        }
        self.pos = after;
        true
    }

    fn expect_char(&mut self, ch: char) -> Result<(), String> {
        self.skip_ws();
        if self.src[self.pos..].starts_with(ch) {
            self.pos += ch.len_utf8();
            Ok(())
        } else {
            Err(format!("expected '{ch}' at {}", self.pos))
        }
    }

    fn consume_semicolon(&mut self) {
        self.skip_ws();
        if self.peek_str(";") {
            self.pos += 1;
        }
    }
}

fn emit_c(program: &Program, target: Target, arch: &str, chip: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str("#include <stdio.h>\n#include <stdint.h>\n\n");
    out.push_str(&format!(
        "/* target={target:?}, arch={arch}, chip={} */\n",
        chip.unwrap_or("none")
    ));
    out.push_str("static int conet_i = 0;\n");
    out.push_str("int main(void) {\n");
    for stmt in &program.statements {
        emit_c_stmt(stmt, 1, &mut out);
    }
    out.push_str("    return 0;\n}\n");
    out
}

fn emit_c_stmt(stmt: &Stmt, indent: usize, out: &mut String) {
    let pad = "    ".repeat(indent);
    match stmt {
        Stmt::Let { name, expr } => {
            out.push_str(&format!("{pad}long long {name} = ({});\n", emit_c_expr(expr)));
        }
        Stmt::Assign { name, expr } => {
            out.push_str(&format!("{pad}{name} = ({});\n", emit_c_expr(expr)));
        }
        Stmt::Shout(expr) => match expr {
            Expr::Str(s) => out.push_str(&format!("{pad}printf(\"{s}\\n\");\n")),
            _ => out.push_str(&format!(
                "{pad}printf(\"%lld\\n\", (long long)({}));\n",
                emit_c_expr(expr)
            )),
        },
        Stmt::If {
            cond,
            then_body,
            else_body,
        } => {
            out.push_str(&format!("{pad}if ({}) {{\n", emit_c_expr(cond)));
            for s in then_body {
                emit_c_stmt(s, indent + 1, out);
            }
            out.push_str(&format!("{pad}}}"));
            if !else_body.is_empty() {
                out.push_str(" else {\n");
                for s in else_body {
                    emit_c_stmt(s, indent + 1, out);
                }
                out.push_str(&format!("{pad}}}\n"));
            } else {
                out.push('\n');
            }
        }
        Stmt::LoopCount { count, body } => {
            out.push_str(&format!(
                "{pad}for (int i = 0; i < (int)({}); i++) {{ conet_i = i;\n",
                emit_c_expr(count)
            ));
            for s in body {
                emit_c_stmt(s, indent + 1, out);
            }
            out.push_str(&format!("{pad}}}\n"));
        }
        Stmt::LoopForever(body) => {
            out.push_str(&format!("{pad}for (int _k = 0; _k < 1; _k++) {{\n"));
            for s in body {
                emit_c_stmt(s, indent + 1, out);
            }
            out.push_str(&format!("{pad}}}\n"));
        }
        Stmt::ExprStmt(expr) => {
            out.push_str(&format!("{pad}{};\n", emit_c_expr(expr)));
        }
        Stmt::Return(Some(expr)) => {
            out.push_str(&format!("{pad}return (int)({});\n", emit_c_expr(expr)));
        }
        Stmt::Return(None) => {
            out.push_str(&format!("{pad}return 0;\n"));
        }
    }
}

fn emit_c_expr(expr: &Expr) -> String {
    match expr {
        Expr::Int(v) => v.to_string(),
        Expr::Str(s) => format!("\"{s}\""),
        Expr::Bool(b) => if *b { "1" } else { "0" }.to_string(),
        Expr::Ident(name) => name.clone(),
        Expr::Binary { left, op, right } => {
            format!("({} {op} {})", emit_c_expr(left), emit_c_expr(right))
        }
        Expr::Field { target, name } => format!("{}_{name}", emit_c_expr(target)),
        Expr::Index { target, index } => format!("{}[{}]", emit_c_expr(target), emit_c_expr(index)),
        Expr::Call { callee, args } => {
            let args_s: Vec<String> = args.iter().map(emit_c_expr).collect();
            format!("{}({})", emit_c_expr(callee), args_s.join(", "))
        }
    }
}

fn emit_js(program: &Program) -> String {
    let mut out = String::new();
    out.push_str("function main() {\n");
    for stmt in &program.statements {
        emit_js_stmt(stmt, 1, &mut out);
    }
    out.push_str("}\nmain();\n");
    out
}

fn emit_js_stmt(stmt: &Stmt, indent: usize, out: &mut String) {
    let pad = "  ".repeat(indent);
    match stmt {
        Stmt::Let { name, expr } => {
            out.push_str(&format!("{pad}let {name} = {};\n", emit_js_expr(expr)));
        }
        Stmt::Assign { name, expr } => {
            out.push_str(&format!("{pad}{name} = {};\n", emit_js_expr(expr)));
        }
        Stmt::Shout(expr) => {
            out.push_str(&format!("{pad}console.log({});\n", emit_js_expr(expr)));
        }
        Stmt::If {
            cond,
            then_body,
            else_body,
        } => {
            out.push_str(&format!("{pad}if ({}) {{\n", emit_js_expr(cond)));
            for s in then_body {
                emit_js_stmt(s, indent + 1, out);
            }
            out.push_str(&format!("{pad}}}"));
            if !else_body.is_empty() {
                out.push_str(" else {\n");
                for s in else_body {
                    emit_js_stmt(s, indent + 1, out);
                }
                out.push_str(&format!("{pad}}}\n"));
            } else {
                out.push('\n');
            }
        }
        Stmt::LoopCount { count, body } => {
            out.push_str(&format!(
                "{pad}for (let i = 0; i < {}; i++) {{\n",
                emit_js_expr(count)
            ));
            for s in body {
                emit_js_stmt(s, indent + 1, out);
            }
            out.push_str(&format!("{pad}}}\n"));
        }
        Stmt::LoopForever(body) => {
            out.push_str(&format!("{pad}while (true) {{\n"));
            for s in body {
                emit_js_stmt(s, indent + 1, out);
            }
            out.push_str(&format!("{pad}}}\n"));
        }
        Stmt::ExprStmt(expr) => out.push_str(&format!("{pad}{};\n", emit_js_expr(expr))),
        Stmt::Return(Some(expr)) => out.push_str(&format!("{pad}return {};\n", emit_js_expr(expr))),
        Stmt::Return(None) => out.push_str(&format!("{pad}return;\n")),
    }
}

fn emit_js_expr(expr: &Expr) -> String {
    match expr {
        Expr::Int(v) => v.to_string(),
        Expr::Str(s) => format!("\"{s}\""),
        Expr::Bool(b) => b.to_string(),
        Expr::Ident(name) => name.clone(),
        Expr::Binary { left, op, right } => {
            format!("({} {op} {})", emit_js_expr(left), emit_js_expr(right))
        }
        Expr::Field { target, name } => format!("{}.{name}", emit_js_expr(target)),
        Expr::Index { target, index } => format!("{}[{}]", emit_js_expr(target), emit_js_expr(index)),
        Expr::Call { callee, args } => {
            let args_s: Vec<String> = args.iter().map(emit_js_expr).collect();
            format!("{}({})", emit_js_expr(callee), args_s.join(", "))
        }
    }
}
