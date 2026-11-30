//! Load the closed UTF-8 Java source tree for the formal source entry.

use crate::error::PipelineError;
use simulator_parser::{parse, JavaProgram, ParseOptions};
use std::{fs, path::{Path, PathBuf}};

fn collect_java_paths(dir: &Path, paths: &mut Vec<PathBuf>) {
    // Directory symlinks are not followed, so a cyclic tree cannot recurse.
    for entry in fs::read_dir(dir).expect("a readable source directory") {
        let entry = entry.expect("a readable source entry");
        let kind = entry.file_type().expect("a readable source entry type");
        let path = entry.path();
        if kind.is_dir() {
            collect_java_paths(&path, paths);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("java") {
            paths.push(path);
        }
    }
}

pub fn parse_source_directory(root: &Path) -> Result<JavaProgram, PipelineError> {
    let mut paths = Vec::new();
    collect_java_paths(root, &mut paths);
    paths.sort();
    let mut program = JavaProgram::new();
    let options = ParseOptions::default();
    for path in paths {
        let file = path.to_str().expect("source paths are UTF-8");
        let bytes = fs::read(&path).expect("a readable source file");
        let content = std::str::from_utf8(&bytes).expect("source files are UTF-8");
        let parsed = parse(content, file, &options).map_err(|error| {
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
