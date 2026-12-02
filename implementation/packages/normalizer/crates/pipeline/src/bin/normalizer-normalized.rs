//! Closed normalized Java/project entry. Does not load semantic plugins.
#[path = "input/carrier.rs"]
mod carrier;
#[path = "input/diagnostics.rs"]
mod diagnostics;
#[path = "input/manifests.rs"]
mod manifests;

use normalizer_engine::kernel_input::Loaded;
use normalizer_feedback::PanicFeedback;

fn source_request(error: String, locator: &str) -> String {
    if locator.contains('#') && !locator.chars().any(char::is_control) {
        format!("{error}\nentry={locator}")
    } else {
        error
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (mode, operands) = args.split_first().unwrap_or_else(|| {
        normalizer_feedback::unreachable!("the private executor always receives a request verb")
    });
    let mode = mode.as_str();
    if matches!(mode, "--source" | "--project" | "--check-input-manifests") {
        math::normalize::validate_budget_environment()
            .map_err(|detail| format!("[NORM-BUDGET-CONFIG] {detail}"))?;
    }
    match (mode, operands) {
        ("--list-diagnostics", []) => print!("{}", diagnostics::markdown()),
        ("--format-diagnostic", [format]) if matches!(format.as_str(), "human" | "json") => {
            let text = std::io::read_to_string(std::io::stdin()).map_err(|e| e.to_string())?;
            eprint!("{}", diagnostics::render(&text, format == "json"));
        }
        ("--check-input-manifests", [root]) => manifests::check(std::path::Path::new(root))?,
        ("--project", [path, entry, locator]) => {
            print!(
                "{}",
                carrier::read_project(std::path::Path::new(path))
                    .and_then(|loaded| loaded.render_entry(entry))
                    .map_err(|error| source_request(error, locator))?
            );
        }
        ("--source", [root, entry]) => {
            let path = std::path::Path::new(root);
            if !path.is_dir() {
                return Err("[NORM-SOURCE] expected existing directory".into());
            }
            manifests::check(path)?;
            let input = java_frontend::lower(path, entry).map_err(|e| source_request(e, entry))?;
            let selected = input.entry.clone();
            let result = Loaded::from_lowered(input)
                .and_then(|loaded| loaded.render_entry(&selected))
                .map_err(|e| source_request(e, entry))?;
            print!("{result}");
        }
        _ => normalizer_feedback::unreachable!(
            "the public CLI and TypeScript adapter emit only known kernel requests"
        ),
    }
    Ok(())
}
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    match std::panic::catch_unwind(run) {
        Ok(Ok(())) => (),
        Ok(Err(error)) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
        Err(payload) => {
            let fallback = PanicFeedback {
                kind: normalizer_feedback::PanicKind::Unexpected,
                reason: "untyped kernel panic".into(),
                location: None,
                target: None,
                implementation_location: std::panic::Location::caller(),
            };
            diagnostics::emit_panic(payload.downcast_ref::<PanicFeedback>().unwrap_or(&fallback));
            std::process::exit(1);
        }
    }
}
