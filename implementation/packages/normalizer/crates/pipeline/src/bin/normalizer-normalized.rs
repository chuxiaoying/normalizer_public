//! Closed normalized Java/project entry. Does not load semantic plugins.
#[path = "input/carrier.rs"]
mod carrier;
#[path = "input/diagnostics.rs"]
mod diagnostics;
#[path = "input/manifests.rs"]
mod manifests;

use math::domains::decimal::DecimalResourceLimit;
use normalizer_engine::formatting::sql::LetPlanLimit;
use normalizer_engine::kernel_input::Loaded;

fn source_request(error: String, locator: &str) -> String {
    if locator.contains('#') && !locator.chars().any(char::is_control) {
        format!("{error}\nentry={locator}")
    } else {
        error
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (mode, operands) = args
        .split_first()
        .unwrap_or_else(|| unreachable!("the private executor always receives a request verb"));
    let mode = mode.as_str();
    if matches!(mode, "--source" | "--project" | "--check-input-manifests") {
        math::normalize::validate_budget_environment()
            .map_err(|detail| format!("[NORM-BUDGET-CONFIG] {detail}"))?;
    }
    match (mode, operands) {
        ("--list-diagnostics", []) => print!("{}", diagnostics::markdown()),
        ("--format-diagnostic", [format]) => {
            let text = std::io::read_to_string(std::io::stdin()).map_err(|e| e.to_string())?;
            eprint!("{}", diagnostics::render(&text, format == "json"));
        }
        ("--check-input-manifests", [root]) => {
            manifests::check(std::path::Path::new(root))?
        }
        ("--project", [path, entry, locator]) => {
            let result = carrier::read_project(std::path::Path::new(path))
                .and_then(|loaded| loaded.render_entry(entry))
                .map_err(|error| source_request(error, locator))?;
            print!("{result}");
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
        _ => unreachable!("the public CLI and TypeScript adapter emit only known kernel requests"),
    }
    Ok(())
}
fn main() {
    // A proven analysis limit aborts execution rather than publishing a
    // partial normal form. Keep unexpected panics on the ordinary error path.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        if !panic.payload().is::<math::NormalizationLimit>()
            && !panic.payload().is::<DecimalResourceLimit>()
            && !panic.payload().is::<LetPlanLimit>()
            && !panic.payload().is::<normalizer_engine::AnalysisAbort>()
        {
            default_hook(panic);
        }
    }));
    match std::panic::catch_unwind(run) {
        Ok(Ok(())) => (),
        Ok(Err(e)) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
        Err(payload) => {
            if let Some(abort) = payload.downcast_ref::<normalizer_engine::AnalysisAbort>() {
                diagnostics::emit(
                    "NORM-OUT-OF-SOURCE",
                    "Panic: not-support; unsupported non-external call without source",
                    Some(&abort.location),
                    Some(&abort.target),
                );
                std::process::exit(1);
            }
            let limit = payload
                .downcast_ref::<math::NormalizationLimit>()
                .map(ToString::to_string)
                .or_else(|| {
                    payload
                        .downcast_ref::<DecimalResourceLimit>()
                        .map(ToString::to_string)
                })
                .or_else(|| {
                    payload
                        .downcast_ref::<LetPlanLimit>()
                        .map(ToString::to_string)
                });
            if let Some(limit) = limit {
                diagnostics::emit("NORM-ANALYSIS-INCOMPLETE", &limit, None, None);
            } else {
                eprintln!("[NORM-ENGINE-FAILURE] no successful result produced");
            }
            std::process::exit(1);
        }
    }
}
