//! Public CLI presentation boundary. Legacy stage messages are decoded only
//! here, never used to decide source-language control flow.
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{PanicFeedback, PanicKind};
use serde::{Deserialize, Serialize};

const CATALOG: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../tools/diagnostics/catalog.tsv"
));

#[derive(Clone, Copy)]
struct Definition<'a> {
    code: &'a str,
    kind: &'a str,
    stage: &'a str,
    summary: &'a str,
    action: &'a str,
    design: &'a str,
}

fn definitions() -> impl Iterator<Item = Definition<'static>> {
    CATALOG.lines().filter_map(|line| {
        // The compiled registry contains comments and complete records only.
        if line.starts_with('#') {
            return None;
        }
        let mut fields = line.split('|');
        Some(Definition {
            code: fields.next().expect_invariant("diagnostic code"),
            kind: fields.next().expect_invariant("diagnostic kind"),
            stage: fields.next().expect_invariant("diagnostic stage"),
            summary: fields.next().expect_invariant("diagnostic summary"),
            action: fields.next().expect_invariant("diagnostic action"),
            design: fields.next().expect_invariant("diagnostic reference"),
        })
    })
}

fn definition(code: &str) -> Option<Definition<'static>> {
    definitions().find(|candidate| candidate.code == code)
}

fn leading(raw: &str) -> Option<(&str, &str)> {
    let (code, message) = raw.strip_prefix('[')?.split_once(']')?;
    Some((code, message.trim_start()))
}

fn strip_known_envelope(line: &str) -> (&str, &str) {
    if let Some(rest) = line.strip_prefix("SCENARIO_MODULE_INPUT:") {
        return ("NORM-SCENARIO-INPUT", rest.trim_start());
    }
    leading(line).unwrap_or(("", line))
}

#[derive(Serialize)]
struct Diagnostic {
    schema: &'static str,
    code: &'static str,
    kind: &'static str,
    stage: &'static str,
    summary: &'static str,
    action: &'static str,
    design: &'static str,
    result: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    panic_kind: Option<PanicKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    implementation_location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cause_code: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_code: Option<String>,
    details: Vec<String>,
}

fn location(message: &str) -> Option<&str> {
    let text = message.split_once("location=")?.1;
    let end = [" target=", " problem="]
        .iter()
        .filter_map(|delimiter| text.find(delimiter))
        .min()
        .unwrap_or(text.len());
    let value = text[..end].trim();
    (!value.is_empty()).then_some(value)
}

#[derive(Deserialize)]
struct PrivateFailure {
    code: Option<String>,
    panic_kind: Option<PanicKind>,
    implementation_location: Option<String>,
    message: String,
    location: Option<String>,
    target: Option<String>,
    tool_code: Option<String>,
}

fn record(
    def: Definition<'static>,
    location: Option<String>,
    target: Option<String>,
    cause_code: Option<&'static str>,
    details: Vec<String>,
) -> Diagnostic {
    Diagnostic {
        schema: "normalizer.diagnostic/1",
        code: def.code,
        kind: def.kind,
        stage: def.stage,
        summary: def.summary,
        action: def.action,
        design: def.design,
        result: "not-produced",
        panic_kind: None,
        implementation_location: None,
        location,
        target,
        cause_code,
        tool_code: None,
        details,
    }
}

fn diagnose(raw: &str) -> Diagnostic {
    let mut lines = raw
        .trim()
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with("[normalizer:"));
    let first = lines.next().unwrap_or_default().trim_start();
    if let Some(payload) = first.strip_prefix("@normalizer-diagnostic ") {
        // A producer that claims the private protocol cannot fall through to
        // the legacy human-text path. Render one typed invariant diagnostic.
        let Ok(frame) = serde_json::from_str::<PrivateFailure>(payload) else {
            return protocol_violation("malformed private diagnostic frame");
        };
        let code = match (frame.panic_kind, frame.code.as_deref()) {
            (Some(PanicKind::NotSupport), Some("NORM-TS-ANY")) => "NORM-TS-ANY",
            (Some(kind), None) => panic_code(kind),
            (None, Some(code)) => code,
            _ => return protocol_violation("invalid code for the private Panic type"),
        };
        let Some(def) = definition(code) else {
            return protocol_violation("private diagnostic codes must be registered");
        };
        let mut diagnostic = record(def, frame.location, frame.target, None, vec![frame.message]);
        diagnostic.tool_code = frame.tool_code;
        diagnostic.panic_kind = frame.panic_kind;
        diagnostic.implementation_location = frame.implementation_location;
        return diagnostic;
    }
    let (code, mut first_detail) = strip_known_envelope(first);
    let def = definition(code).unwrap_or_else(|| {
        // Node and the launcher already classify I/O at the source.
        // Untagged failures are not a second transport protocol.
        first_detail = first;
        definition("NORM-ENGINE-FAILURE").expect_invariant("fallback diagnostic")
    });
    // Older semantically tagged errors keep their detail. The renderer owns
    // the only public kind field; do not echo the legacy prefix twice.
    if let Some((_, detail)) = first_detail
        .strip_prefix("kind=")
        .and_then(|rest| rest.split_once(' '))
    {
        first_detail = detail;
    }
    let mut details: Vec<_> = std::iter::once(first_detail)
        .chain(lines)
        .filter(|line| {
            !line.trim().is_empty()
                && !line.starts_with("result=")
                && (!line.starts_with("note: run with `RUST_BACKTRACE")
                    || std::env::var_os("NORMALIZER_DIAGNOSTIC_DEBUG").is_some())
        })
        .collect();
    if def.code == "NORM-ENGINE-FAILURE"
        && first.starts_with("thread ")
        && std::env::var_os("NORMALIZER_DIAGNOSTIC_DEBUG").is_none()
    {
        details.clear();
    }
    let cause_code = details.iter().find_map(|line| {
        // Recognize a leading cause, not arbitrary bracketed source text.
        let line = line.strip_prefix("problem=").unwrap_or(line);
        let (code, _) = leading(line)?;
        definition(code)
            .filter(|cause| cause.code != def.code)
            .map(|cause| cause.code)
    });
    record(
        def,
        location(first_detail).map(str::to_owned),
        None,
        cause_code,
        details.into_iter().map(str::to_owned).collect(),
    )
}

fn protocol_violation(reason: &str) -> Diagnostic {
    let kind = PanicKind::Unreachable;
    let def = definition(panic_code(kind)).expect_invariant("internal failure is registered");
    let mut diagnostic = record(def, None, None, None, vec![reason.to_owned()]);
    diagnostic.panic_kind = Some(kind);
    diagnostic
}

fn panic_code(kind: PanicKind) -> &'static str {
    match kind {
        PanicKind::Unreachable | PanicKind::Unexpected => "NORM-ENGINE-FAILURE",
        PanicKind::NotSupport => "NORM-OUT-OF-SOURCE",
        PanicKind::Capacity => "NORM-ANALYSIS-INCOMPLETE",
    }
}

pub(super) fn emit_panic(feedback: &PanicFeedback) {
    // JS sends the same private frame. Only render() decides its public code.
    let implementation_location = std::env::var_os("NORMALIZER_DIAGNOSTIC_DEBUG").map(|_| {
        let at = feedback.implementation_location;
        let file = at
            .file()
            .rsplit_once("/crates/")
            .map_or(at.file(), |(_, suffix)| suffix);
        format!("{}:{}:{}", file, at.line(), at.column())
    });
    let frame = serde_json::json!({
        "panic_kind": feedback.kind,
        "message": feedback.reason,
        "location": feedback.location,
        "target": feedback.target,
        "implementation_location": implementation_location,
    });
    eprintln!("@normalizer-diagnostic {frame}");
}

pub(super) fn render(raw: &str, json: bool) -> String {
    let d = diagnose(raw);
    if json {
        return format!(
            "{}\n",
            serde_json::to_string(&d).expect_invariant("serialize diagnostic")
        );
    }
    let mut rendered = format!("[{}] kind={} stage={}\n", d.code, d.kind, d.stage);
    if let Some(kind) = d.panic_kind {
        rendered.push_str(&format!("panic_kind={}\n", kind.label()));
    }
    if let Some(location) = d.implementation_location.as_deref() { normalizer_feedback::unexpected("coverage blind spot: pipeline/src/bin/input/diagnostics.rs:251:12") }
    if let Some(cause) = d.cause_code {
        rendered.push_str(&format!("cause={cause}\n"));
    }
    if let Some(tool_code) = d.tool_code.as_deref() {
        rendered.push_str(&format!("tool_code={tool_code}\n"));
    }
    if let Some(target) = d.target.as_deref() {
        rendered.push_str(&format!("target={target}\n"));
    }
    if let Some(location) = d.location.as_deref() {
        if !d.details.iter().any(|line| line.contains("location=")) {
            rendered.push_str(&format!("location={location}\n"));
        }
    }
    for line in d.details {
        rendered.push_str(&line);
        rendered.push('\n');
    }
    rendered.push_str(&format!(
        "summary={}\nnext={}\ndesign={}\nresult={}\n",
        d.summary, d.action, d.design, d.result
    ));
    rendered
}

pub(super) fn markdown() -> String {
    let mut text = String::from(
        "# CLI 错误码\n\n由唯一[诊断目录](../tools/diagnostics/catalog.tsv)生成，可运行 `implementation/tools/normalizer errors` 查看。设计编号见[设计章节](../../design/README.md#设计章节)；工程接口不是业务语义。\n\n| 错误码 | 类别 | 阶段 | 怎么读 | 下一步 | 依据 |\n| --- | --- | --- | --- | --- | --- |\n",
    );
    for d in definitions() {
        text.push_str(&format!(
            "| `{}` | {} | {} | {} | {} | {} |\n",
            d.code, d.kind, d.stage, d.summary, d.action, d.design
        ));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_unique() {
        let mut seen = std::collections::BTreeSet::new();
        for d in definitions() {
            assert!(seen.insert(d.code) && !d.action.is_empty() && !d.design.is_empty());
        }
    }

    #[test]
    fn intentional_abort_is_not_an_engine_failure() {
        let d = diagnose("[NORM-OUT-OF-SOURCE] kind=ABORT location=src/main.ts:3:10 target=raw.trim: Panic: not-support");
        assert_eq!(
            (d.code, d.kind, d.location.as_deref()),
            ("NORM-OUT-OF-SOURCE", "ABORT", Some("src/main.ts:3:10"))
        );
        assert!(d.details[0].contains("not-support"));
    }

    #[test]
    fn private_failure_is_typed_even_with_profiling() {
        let d = diagnose(
            r#"[normalizer:parse#1] parse
@normalizer-diagnostic {"code":"NORM-INPUT-IO","message":"cannot read input","location":"src/main.ts","target":"entry"}"#,
        );
        assert_eq!(d.code, "NORM-INPUT-IO");
        assert_eq!(d.location.as_deref(), Some("src/main.ts"));
        assert_eq!(d.target.as_deref(), Some("entry"));
        assert_eq!(d.details, ["cannot read input"]);
    }

    #[test]
    fn specific_link_failure_preserves_the_import_detail() {
        let d = diagnose("[SOURCE-LINK-FAILED] kind=PREPROCESS_REQUIRED location=project\nproblem=[NORM-IMPORT] missing import");
        assert_eq!(d.code, "SOURCE-LINK-FAILED");
        assert!(d.details[1].contains("[NORM-IMPORT]"));
    }
}
