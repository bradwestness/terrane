//! Parser for stateful host fixture scenarios (`#### Scenario:`) supporting single- and
//! multi-step `Given` / `When` / `Then` chains over `SimDb`, `SimFs`, and `SimHttp`.

use crate::spec::ast::{
    CaseValue, ExportSpec, ScenarioAssert, ScenarioSetup, ScenarioStep, SpecParseError,
    StatefulScenario,
};
use crate::spec::markdown_helpers::{md_err, parse_u64_num};
use crate::spec::markdown_values::{
    parse_case_value, parse_int_or_const, parse_typed_val_with_consts, split_top_level_commas,
};
use crate::wasm::TypedVal;
use std::collections::BTreeMap;

/// Stateful builder hydrating a single `#### Scenario: <label>` subsection.
#[derive(Debug, Clone)]
pub(crate) struct StatefulScenarioBuilder {
    label: Option<String>,
    start_line: usize,
    givens: Vec<ScenarioSetup>,
    steps: Vec<ScenarioStep>,
}

impl StatefulScenarioBuilder {
    pub(crate) fn from_label(label: Option<String>, start_line: usize) -> Self {
        Self {
            label,
            start_line,
            givens: Vec::new(),
            steps: Vec::new(),
        }
    }

    pub(crate) fn handle_bullet(
        &mut self,
        bullet: &str,
        line_no: usize,
        exports: &[ExportSpec],
        _owner_idx: usize,
        consts: &BTreeMap<String, TypedVal>,
    ) -> Result<(), SpecParseError> {
        let trimmed = bullet.trim();
        if let Some(rest) = strip_kw(trimmed, "Given") {
            if !self.steps.is_empty() {
                return Err(md_err(
                    line_no,
                    "'- Given' bullets must appear before the first '- When' step in '#### Scenario:'",
                ));
            }
            let clause = unwrap_backticks(rest);
            self.givens
                .push(parse_given_clause(clause, line_no, consts)?);
            return Ok(());
        }
        if let Some(rest) = strip_kw(trimmed, "When") {
            let clause = unwrap_backticks(rest);
            let (callee, args) = parse_when_clause(clause, line_no, exports, consts)?;
            self.steps.push(ScenarioStep {
                callee,
                args,
                assertions: Vec::new(),
            });
            return Ok(());
        }
        if let Some(rest) = strip_kw(trimmed, "Then") {
            let Some(step) = self.steps.last_mut() else {
                return Err(md_err(
                    line_no,
                    "'- Then' assertion must follow a '- When' step in '#### Scenario:'",
                ));
            };
            let clause = unwrap_backticks(rest);
            step.assertions
                .push(parse_then_clause(clause, line_no, consts)?);
            return Ok(());
        }
        Err(md_err(
            line_no,
            format!(
                "invalid '#### Scenario:' bullet '{trimmed}'; expected '- Given ...', '- When ...', or '- Then ...'"
            ),
        ))
    }

    pub(crate) fn finish(self, exp: &ExportSpec) -> Result<StatefulScenario, SpecParseError> {
        if self.steps.is_empty() {
            return Err(md_err(
                self.start_line,
                "'#### Scenario:' requires at least one '- When `<fn>(...)`' bullet",
            ));
        }
        if !self.steps.iter().any(|s| !s.assertions.is_empty()) {
            return Err(md_err(
                self.start_line,
                "'#### Scenario:' requires at least one '- Then ...' assertion",
            ));
        }
        Ok(StatefulScenario {
            owner: exp.name.clone(),
            label: self.label,
            givens: self.givens,
            steps: self.steps,
        })
    }
}

fn strip_kw<'a>(s: &'a str, kw: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(kw)?;
    let first = rest.chars().next()?;
    if first.is_ascii_whitespace() || first == ':' {
        Some(rest.trim_start_matches(':').trim())
    } else {
        None
    }
}

fn unwrap_backticks(s: &str) -> &str {
    let t = s.trim();
    t.strip_prefix('`')
        .and_then(|r| r.strip_suffix('`'))
        .map_or(t, str::trim)
}

fn parse_bytes_val(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
    ctx: &str,
) -> Result<Vec<u8>, SpecParseError> {
    match parse_typed_val_with_consts(raw, line_no, consts)? {
        TypedVal::Bytes(b) => Ok(b),
        other => Err(md_err(
            line_no,
            format!("{ctx} requires a string/bytes literal, got {other}"),
        )),
    }
}

fn parse_string_val(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
    ctx: &str,
) -> Result<String, SpecParseError> {
    let bytes = parse_bytes_val(raw, line_no, consts, ctx)?;
    String::from_utf8(bytes).map_err(|_| md_err(line_no, format!("{ctx} must be valid UTF-8")))
}

/// Parses `prefix["<key>"]<tail>` or `prefix['<key>']<tail>` and returns `(key, tail.trim())`.
fn parse_indexed_target<'a>(
    s: &'a str,
    prefix: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<Option<(String, &'a str)>, SpecParseError> {
    let Some(after_open) = s.strip_prefix(prefix).and_then(|r| r.strip_prefix('[')) else {
        return Ok(None);
    };
    let mut quote_ch: u8 = 0;
    let mut esc = false;
    let mut close_idx = None;
    for (idx, b) in after_open.bytes().enumerate() {
        if quote_ch != 0 {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == quote_ch {
                quote_ch = 0;
            }
        } else if b == b'"' || b == b'\'' {
            quote_ch = b;
        } else if b == b']' {
            close_idx = Some(idx);
            break;
        }
    }
    let Some(end) = close_idx else {
        return Err(md_err(
            line_no,
            format!("unclosed '[' in '{prefix}[...]' clause"),
        ));
    };
    let key = parse_string_val(
        after_open[..end].trim(),
        line_no,
        consts,
        &format!("{prefix} key"),
    )?;
    Ok(Some((key, after_open[end + 1..].trim())))
}

fn parse_given_clause(
    clause: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<ScenarioSetup, SpecParseError> {
    if let Some((key, rest)) = parse_indexed_target(clause, "db", line_no, consts)? {
        if rest == "is absent" {
            return Ok(ScenarioSetup::DbAbsent { key });
        }
        if let Some(val_raw) = rest.strip_prefix('=').filter(|r| !r.starts_with('=')) {
            let value = parse_bytes_val(val_raw.trim(), line_no, consts, "Given db value")?;
            return Ok(ScenarioSetup::DbSet { key, value });
        }
        return Err(md_err(
            line_no,
            format!(
                "invalid Given db clause '{clause}'; expected 'db[\"k\"] = \"...\"' or 'db[\"k\"] is absent'"
            ),
        ));
    }
    if let Some((path, rest)) = parse_indexed_target(clause, "fs", line_no, consts)? {
        if let Some(val_raw) = rest.strip_prefix('=').filter(|r| !r.starts_with('=')) {
            let value = parse_bytes_val(val_raw.trim(), line_no, consts, "Given fs value")?;
            return Ok(ScenarioSetup::FsSet { path, value });
        }
        return Err(md_err(
            line_no,
            format!("invalid Given fs clause '{clause}'; expected 'fs[\"path\"] = \"...\"'"),
        ));
    }
    if let Some(eq_rest) = clause
        .strip_prefix("seed")
        .and_then(|r| r.trim_start().strip_prefix('='))
    {
        let raw = eq_rest.trim();
        let seed = if let Some(v) = parse_int_or_const(raw, consts) {
            u64::try_from(v).map_err(|_| md_err(line_no, "seed must be non-negative"))?
        } else {
            parse_u64_num(raw, line_no)?
        };
        return Ok(ScenarioSetup::Seed(seed));
    }
    if let Some(rest) = clause
        .strip_prefix("http")
        .filter(|r| r.starts_with(char::is_whitespace))
    {
        return parse_http_mock(rest.trim(), line_no, consts);
    }
    Err(md_err(
        line_no,
        format!(
            "invalid Given clause '{clause}'; expected db[\"k\"] = ..., fs[\"p\"] = ..., http METHOD \"url\" -> status \"body\", or seed = N"
        ),
    ))
}

fn parse_http_mock(
    rest: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<ScenarioSetup, SpecParseError> {
    let Some((lhs, rhs)) = rest.split_once("->") else {
        return Err(md_err(
            line_no,
            "invalid Given http mock; expected 'http METHOD \"url\" -> <status> \"<body>\"'",
        ));
    };
    let (method, url) = parse_http_method_url(lhs.trim(), line_no, consts, "Given http mock")?;
    let rhs = rhs.trim();
    let (status_raw, body_raw) = match rhs.split_once(char::is_whitespace) {
        Some((s, b)) => (s.trim(), b.trim()),
        None => (rhs, "\"\""),
    };
    let status = parse_status_code(status_raw, line_no)?;
    let body = parse_bytes_val(body_raw, line_no, consts, "Given http response body")?;
    Ok(ScenarioSetup::HttpMock {
        method,
        url,
        status,
        body,
    })
}

fn parse_http_method_url(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
    ctx: &str,
) -> Result<(String, String), SpecParseError> {
    let Some((method_raw, url_raw)) = raw.split_once(char::is_whitespace) else {
        return Err(md_err(
            line_no,
            format!("invalid {ctx}; expected 'METHOD \"url\"'"),
        ));
    };
    let method = method_raw.trim().to_ascii_uppercase();
    if !matches!(method.as_str(), "GET" | "POST" | "PUT" | "PATCH" | "DELETE") {
        return Err(md_err(
            line_no,
            format!("unsupported HTTP method '{method}' in {ctx}"),
        ));
    }
    let url = parse_string_val(url_raw.trim(), line_no, consts, &format!("{ctx} URL"))?;
    Ok((method, url))
}

fn parse_status_code(raw: &str, line_no: usize) -> Result<u16, SpecParseError> {
    let code: u16 = raw
        .parse()
        .map_err(|_| md_err(line_no, format!("invalid HTTP status code '{raw}'")))?;
    if !(100..=599).contains(&code) {
        return Err(md_err(
            line_no,
            format!("HTTP status code {code} out of range 100..=599"),
        ));
    }
    Ok(code)
}

fn parse_when_clause(
    clause: &str,
    line_no: usize,
    exports: &[ExportSpec],
    consts: &BTreeMap<String, TypedVal>,
) -> Result<(String, Vec<CaseValue>), SpecParseError> {
    let Some(open) = clause.find('(') else {
        return Err(md_err(
            line_no,
            format!("invalid When clause '{clause}'; expected '<fn>(...)'"),
        ));
    };
    if !clause.ends_with(')') {
        return Err(md_err(
            line_no,
            format!("invalid When clause '{clause}'; missing closing ')'"),
        ));
    }
    let callee = clause[..open].trim();
    let Some(exp) = exports.iter().find(|e| e.name == callee) else {
        return Err(md_err(
            line_no,
            format!("When clause invokes unknown export '{callee}'"),
        ));
    };
    let inner = clause[open + 1..clause.len() - 1].trim();
    let mut args = Vec::new();
    if !inner.is_empty() {
        for part in split_top_level_commas(inner, line_no)? {
            args.push(parse_case_value(part.trim(), line_no, consts)?);
        }
    }
    if args.len() != exp.params.len() {
        return Err(md_err(
            line_no,
            format!(
                "When call '{}' has {} argument(s), expected {}",
                exp.name,
                args.len(),
                exp.params.len()
            ),
        ));
    }
    Ok((exp.name.clone(), args))
}

fn parse_then_clause(
    clause: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<ScenarioAssert, SpecParseError> {
    if let Some((key, rest)) = parse_indexed_target(clause, "db", line_no, consts)? {
        if rest == "is absent" {
            return Ok(ScenarioAssert::DbAbsent { key });
        }
        if let Some(val_raw) = rest.strip_prefix("==") {
            let value = parse_bytes_val(val_raw.trim(), line_no, consts, "Then db value")?;
            return Ok(ScenarioAssert::DbEq { key, value });
        }
        return Err(md_err(
            line_no,
            format!(
                "invalid Then db assertion '{clause}'; expected 'db[\"k\"] == \"...\"' or 'db[\"k\"] is absent'"
            ),
        ));
    }
    if let Some((path, rest)) = parse_indexed_target(clause, "fs", line_no, consts)? {
        if rest == "is absent" {
            return Ok(ScenarioAssert::FsAbsent { path });
        }
        if let Some(val_raw) = rest.strip_prefix("==") {
            let value = parse_bytes_val(val_raw.trim(), line_no, consts, "Then fs value")?;
            return Ok(ScenarioAssert::FsEq { path, value });
        }
        return Err(md_err(
            line_no,
            format!(
                "invalid Then fs assertion '{clause}'; expected 'fs[\"p\"] == \"...\"' or 'fs[\"p\"] is absent'"
            ),
        ));
    }
    if let Some(rest) = clause
        .strip_prefix("http")
        .filter(|r| r.starts_with(char::is_whitespace))
    {
        return parse_then_http(rest.trim(), line_no, consts);
    }
    if let Some(val_raw) = clause
        .strip_prefix("status")
        .and_then(|r| r.trim_start().strip_prefix("=="))
    {
        return Ok(ScenarioAssert::StatusEq(parse_status_code(
            val_raw.trim(),
            line_no,
        )?));
    }
    if let Some(val_raw) = clause
        .strip_prefix("stdout")
        .and_then(|r| r.trim_start().strip_prefix("=="))
    {
        let s = parse_string_val(val_raw.trim(), line_no, consts, "Then stdout")?;
        return Ok(ScenarioAssert::StdoutEq(s));
    }
    if let Some(rest) = clause.strip_prefix("returns") {
        let rest = rest.trim_start();
        if let Some(val_raw) = rest.strip_prefix("==") {
            return Ok(ScenarioAssert::ReturnsEq(parse_case_value(
                val_raw.trim(),
                line_no,
                consts,
            )?));
        }
        if let Some(val_raw) = rest
            .strip_prefix("contains")
            .filter(|r| r.starts_with(char::is_whitespace))
        {
            let needle = parse_bytes_val(val_raw.trim(), line_no, consts, "Then returns contains")?;
            return Ok(ScenarioAssert::ReturnsContains(needle));
        }
    }
    Err(md_err(
        line_no,
        format!(
            "invalid Then assertion '{clause}'; expected returns ==/contains, status == N, stdout ==, db[...], fs[...], or http METHOD \"url\" was called/was called with .../was not called"
        ),
    ))
}

fn parse_then_http(
    rest: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<ScenarioAssert, SpecParseError> {
    if let Some((lhs, body_raw)) = rest.split_once(" was called with ") {
        let (method, url) = parse_http_method_url(lhs.trim(), line_no, consts, "Then http")?;
        let body = parse_bytes_val(body_raw.trim(), line_no, consts, "Then http request body")?;
        return Ok(ScenarioAssert::HttpCalledWith { method, url, body });
    }
    if let Some(lhs) = rest.strip_suffix(" was called") {
        let (method, url) = parse_http_method_url(lhs.trim(), line_no, consts, "Then http")?;
        return Ok(ScenarioAssert::HttpCalled { method, url });
    }
    if let Some(lhs) = rest.strip_suffix(" was not called") {
        let (method, url) = parse_http_method_url(lhs.trim(), line_no, consts, "Then http")?;
        return Ok(ScenarioAssert::HttpNotCalled { method, url });
    }
    Err(md_err(
        line_no,
        format!(
            "invalid Then http assertion 'http {rest}'; expected 'http METHOD \"url\" was called', 'was called with \"...\"', or 'was not called'"
        ),
    ))
}
