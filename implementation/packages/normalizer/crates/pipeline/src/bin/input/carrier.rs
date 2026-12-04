//! Filesystem transport for the private typed carrier; no source interpretation.
use normalizer_engine::kernel_input::{fail, need, Loaded, Project};
use normalizer_feedback::{raise, PanicKind::Unexpected};
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, String>;

fn canonicalize(path: &Path) -> Result<PathBuf> {
    path.canonicalize().map_err(|error| fail(error.to_string()))
}

fn local_path(root: &Path, relative: &str) -> Result<PathBuf> {
    // The frontend writes fresh private snapshots and emits relative origins.
    // Keep the independent realpath containment check for filesystem changes.
    if Path::new(relative).is_absolute() {
        normalizer_feedback::unreachable!(
            "the TypeScript adapter emits only relative source origins"
        );
    }
    let p = canonicalize(&root.join(relative))?;
    need(p.starts_with(root), "source escapes project")?;
    Ok(p)
}
// A project carries complete source-defined semantics, including unused
// declarations. The entry closure remains lazy; input size is a resource guard.
const MAX_PROJECT_FILE_BYTES: u64 = 32 * 1024 * 1024;
fn check_file_size(size: u64) {
    if size > MAX_PROJECT_FILE_BYTES {
        normalizer_feedback::capacity("carrier file exceeds 32 MiB");
    }
}

fn read_snapshot(path: &Path) -> io::Result<String> {
    let file = std::fs::File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        raise(
            Unexpected,
            "coverage blind spot: pipeline/src/bin/input/carrier.rs:39:8",
            None,
            None,
        )
    }
    check_file_size(metadata.len());
    // Check the actual snapshot too; the observed length can change while
    // reading. Never pass a truncated prefix off as the complete source.
    let mut bytes = Vec::new();
    file.take(MAX_PROJECT_FILE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    check_file_size(bytes.len() as u64);
    String::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn read(path: &Path) -> Result<String> {
    read_snapshot(path).map_err(|error| fail(error.to_string()))
}

pub(super) fn read_project(path: &Path) -> Result<Loaded> {
    let path = canonicalize(path)?;
    let root = path.parent().ok_or_else(|| fail("missing project root"))?;
    let project: Project =
        serde_json::from_str(&read(&path)?).map_err(|error| fail(error.to_string()))?;
    // Function and port excerpts frequently reference the same source.
    // Validate them against one adjacent snapshot without retaining all
    // source files or bypassing path admission for each origin.
    let mut origin_path = None;
    let mut original = String::new();
    for origin in project
        .functions
        .values()
        .map(|f| &f.origin)
        .chain(project.ports.values().map(|p| &p.origin))
    {
        let path = local_path(root, &origin.path)?;
        if origin_path.as_ref() != Some(&path) {
            drop(std::mem::take(&mut original));
            original = read(&path)?;
            origin_path = Some(path);
        }
        if origin.excerpt.trim().is_empty() {
            normalizer_feedback::unreachable!(
                "the TypeScript adapter emits nonempty declaration excerpts"
            );
        }
        (need(
            original.contains(&origin.excerpt),
            "origin excerpt missing or changed",
        )).unwrap_or_else(|_| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: ab564fb99:packages/normalizer/crates/pipeline/src/bin/input/carrier.rs:78:9", None, None));
    }
    Loaded::from_carrier(project)
}
