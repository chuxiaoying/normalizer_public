//! Load the closed UTF-8 Java source tree for the formal source entry.

use crate::error::PipelineError;
use simulator_parser::{parse, JavaProgram};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

fn collect_java_paths(dir: &Path, paths: &mut Vec<PathBuf>) -> Result<(), PipelineError> {
    let Ok(entries) = fs::read_dir(dir) else {
        normalizer_feedback::unexpected("cannot read the selected Java directory");
    };
    for entry in entries {
        let Ok(entry) = entry else {
            normalizer_feedback::unexpected("cannot read a Java source entry");
        };
        let Ok(kind) = entry.file_type() else {
            normalizer_feedback::unexpected("cannot determine the Java source entry type");
        };
        let path = entry.path();
        if kind.is_dir() {
            collect_java_paths(&path, paths)?;
        } else if kind.is_symlink() && path.is_dir() {
            return Err(PipelineError::Resolve(format!(
                "[SOURCE-SYMLINK-DIRECTORY] source walk does not follow {}",
                path.display()
            )));
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("java") {
            paths.push(path);
        }
    }
    Ok(())
}

pub fn parse_source_directory(root: &Path) -> Result<JavaProgram, PipelineError> {
    let Ok(scope) = fs::canonicalize(root) else {
        normalizer_feedback::unexpected("the selected Java directory has no canonical path");
    };
    let mut paths = Vec::new();
    collect_java_paths(root, &mut paths)?;
    if paths.is_empty() {
        return Err(PipelineError::Resolve(
            "[SOURCE-EMPTY] no Java sources supplied".into(),
        ));
    }
    paths.sort();
    let mut program = JavaProgram::new();
    let mut sources = BTreeMap::new();
    for path in paths {
        let Some(file) = path.to_str() else {
            normalizer_feedback::unexpected("unobserved path R136");
        };
        let Ok(resolved) = fs::canonicalize(&path) else {
            normalizer_feedback::unexpected("could not resolve a Java source path");
        };
        if !resolved.starts_with(&scope) {
            return Err(PipelineError::Resolve(format!(
                "[SOURCE-OUTSIDE-ROOT] {file} resolves outside the selected source directory"
            )));
        }
        let Ok(metadata) = fs::metadata(&resolved) else {
            normalizer_feedback::unexpected("could not read Java source metadata");
        };
        if !metadata.is_file() {
            return Err(PipelineError::Resolve(format!(
                "[SOURCE-READ-FAILED] {file} is not a regular source file"
            )));
        }
        if let Some(previous) = sources.insert(resolved.clone(), file.to_owned()) {
            return Err(PipelineError::Resolve(format!(
                "[SOURCE-ALIAS] {previous} and {file} identify the same source file"
            )));
        }
        let Ok(bytes) = fs::read(resolved) else {
            normalizer_feedback::unexpected("could not read a resolved Java source file");
        };
        let content = std::str::from_utf8(&bytes).map_err(|_| {
            PipelineError::Resolve(format!(
                "[SOURCE-DECODE-FAILED] failed to decode {file} as UTF-8"
            ))
        })?;
        let parsed = parse(content, file).map_err(|error| {
            PipelineError::Resolve(crate::preprocess::required(
                "SOURCE-PARSE-FAILED",
                file,
                &error.to_string(),
                "核对源码语法；合法输入被解析器拒绝时保留原样并报告实现缺口，不得跳过文件或改写行为。",
            ))
        })?;
        program.extend_source(parsed);
    }
    program.bind_source_names().map_err(|error| {
        PipelineError::Resolve(crate::preprocess::required(
            "SOURCE-LINK-FAILED",
            &root.display().to_string(),
            &error,
            "使用源码所属的包或明确的导入来定位工程类型。",
        ))
    })?;
    Ok(program)
}
