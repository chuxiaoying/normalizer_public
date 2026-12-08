//! Load the closed UTF-8 Java source tree for the formal source entry.

use crate::error::PipelineError;
use normalizer_feedback::{raise, PanicKind::Unexpected};
use simulator_parser::{parse, JavaProgram};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

fn collect_java_paths(dir: &Path, paths: &mut Vec<PathBuf>) -> Result<(), PipelineError> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Err(PipelineError::Resolve(format!(
            "[SOURCE-WALK-FAILED] {} cannot be opened as a source directory",
            dir.display()
        )));
    };
    for entry in entries {
        let Ok(entry) = entry else {
            raise(Unexpected, "cannot read a Java source entry", None, None);
        };
        let Ok(kind) = entry.file_type() else {
            raise(
                Unexpected,
                "cannot determine the Java source entry type",
                None,
                None,
            );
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
    let scope = fs::canonicalize(root).map_err(|error| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/stages/load.rs:39:56", None, None) })?;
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
        #[cfg(target_os = "macos")]
        let Some(file) = path.to_str() else {
            raise(Unexpected, "unobserved path R136", None, None);
        };
        #[cfg(not(target_os = "macos"))]
        let file = path.to_str().ok_or_else(|| {
            PipelineError::Resolve(format!(
                "[SOURCE-PATH-FAILED] {} is not a UTF-8 source path",
                path.display()
            ))
        })?;
        let Ok(resolved) = fs::canonicalize(&path) else {
            return Err(PipelineError::Resolve(format!(
                "[SOURCE-READ-FAILED] {file} cannot be resolved to a source file"
            )));
        };
        if !resolved.starts_with(&scope) {
            return Err(PipelineError::Resolve(format!(
                "[SOURCE-OUTSIDE-ROOT] {file} resolves outside the selected source directory"
            )));
        }
        let Ok(metadata) = fs::metadata(&resolved) else {
            raise(
                Unexpected,
                "could not read Java source metadata",
                None,
                None,
            );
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
            raise(
                Unexpected,
                "could not read a resolved Java source file",
                None,
                None,
            );
        };
        let content = std::str::from_utf8(&bytes).map_err(|_| {
            PipelineError::Resolve(format!(
                "[SOURCE-DECODE-FAILED] failed to decode {file} as UTF-8"
            ))
        })?;
        let parsed = parse(content, file).map_err(|error| {
            let (code, action) = if error.is_receiver_write() {
                ("NORM-SOURCE-TYPE", "保留 this 的接收者身份；只能向可写变量或字段赋值。")
            } else if error.is_unapproved_local_annotation() {
                ("NORM-IMPORT", "注解必须来自获准的闭合声明；不能静默忽略宿主注解。")
            } else if error.is_standard_directive_signature() {
                ("NORM-SOURCE-TYPE", "按照已登记的 N 标准操作签名核对实参；不要默认舍入模式。")
            } else {
                ("SOURCE-PARSE-FAILED",
                    "核对源码语法；合法输入被解析器拒绝时保留原样并报告实现缺口，不得跳过文件或改写行为。")
            };
            PipelineError::Resolve(crate::preprocess::required(code, file, &error.to_string(), action))
        })?;
        program.extend_source(parsed);
    }
    if let Some((file, host)) = program.unapproved_declaration_annotation() {
        return Err(PipelineError::Resolve(crate::preprocess::required(
            "NORM-IMPORT",
            file,
            &format!("source annotation @{host} is outside the source allowlist"),
            "核对注解的实际声明及准入合同，不要把宿主注解当作已获准的元数据。",
        )));
    }
    program.bind_source_names().map_err(|error| {
        if let Some((location, detail)) = error
            .strip_prefix("[NORM-SOURCE-NAME] ")
            .and_then(|message| message.split_once(": "))
        {
            return PipelineError::Resolve(crate::preprocess::required(
                "NORM-SOURCE-NAME",
                location,
                detail,
                "依据词法作用域核对唯一且可见的变量声明。",
            ));
        }
        PipelineError::Resolve(crate::preprocess::required(
            "SOURCE-LINK-FAILED",
            &root.display().to_string(),
            &error,
            "使用源码所属的包或明确的导入来定位工程类型。",
        ))
    })?;
    Ok(program)
}
