//! 解析入口：Java 源码 → JavaProgram AST。
//!
//! 设计原则：
//! - 纯语法分析，不做类型推断/重载解析/框架识别
//! - 手写递归下降 parser，零外部依赖

use crate::ast::*;
use crate::java_unicode::{self, Surrogates};
use normalizer_feedback::Invariant as _;
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
/// 解析错误。
#[derive(Debug, Clone)]
pub enum ParseError {
    Syntax {
        file: String,
        line: usize,
        col: usize,
        msg: String,
        cause: ParseCause,
    },
}

#[derive(Debug, Clone, Copy)]
pub enum ParseCause {
    Grammar,
    ReceiverWrite,
    StandardDirectiveSignature,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::Syntax {
                file,
                line,
                col,
                msg,
                ..
            } => {
                write!(f, "[PARSE] {}:{}:{}: {}", file, line, col, msg)
            }
        }
    }
}

impl std::error::Error for ParseError {}

impl ParseError {
    pub fn is_standard_directive_signature(&self) -> bool {
        matches!(self, Self::Syntax { cause: ParseCause::StandardDirectiveSignature, .. })
    }

    pub fn is_receiver_write(&self) -> bool {
        matches!(
            self,
            Self::Syntax {
                cause: ParseCause::ReceiverWrite,
                ..
            }
        )
    }
}

/// 解析一个 Java 源码文件，返回包含类定义的 JavaProgram。
pub fn parse(source: &str, file_hint: &str) -> Result<JavaProgram, ParseError> {
    let translated = java_unicode::translate(source)
        .map_err(|(offset, msg)| Parser::new(source, file_hint).err_at(offset, msg))?;
    let input = translated.as_ref().map_or(source, |t| t.text.as_str());
    let surrogates = translated
        .as_ref()
        .map_or_else(Surrogates::default, |t| t.surrogates());
    let mut p = Parser::new(input, file_hint).with_surrogates(surrogates);
    let parsed = p.parse_program();
    let mut prog = p
        .lexical_error
        .take()
        .map_or(parsed, Err)
        .map_err(|error| {
            let Some(t) = &translated else { return error };
            let ParseError::Syntax {
                line,
                col,
                msg,
                cause,
                ..
            } = error;
            Parser::new(source, file_hint).error_at(t.raw_offset(line, col), &msg, cause)
        })?;
    flatten_inner_classes(&mut prog);
    Ok(prog)
}

fn flatten_inner_classes(program: &mut JavaProgram) {
    let mut flattened = Vec::new();
    for class in &mut program.classes {
        collect_inner_classes(class, &mut flattened);
    }
    program.classes.extend(flattened);
}

fn collect_inner_classes(class: &mut JavaClass, out: &mut Vec<JavaClass>) {
    let mut inners = class.take_inner_classes();
    for inner in &mut inners {
        collect_inner_classes(inner, out);
    }
    out.extend(inners);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TransferTargets {
    None,
    Switch,
    Loop,
}

pub(crate) const ANONYMOUS_CLASS_PREFIX: &str = "<anonymous:";

struct AnonymousDeclarations {
    enclosing: String,
    package: String,
    has_unbound_imports: bool,
    classes: BTreeMap<usize, JavaClass>,
}

pub(crate) struct Parser<'a> {
    pub(crate) source: &'a str,
    pub(crate) surrogates: Surrogates<'a>,
    pub(crate) pos: usize,
    lexical_error: Option<ParseError>,
    pub(crate) file: String,
    /// 显式 import 的 FQN 列表（`import x.y.Z;`）——parser 只收集，不做 FQN 化
    pub(crate) imports: Vec<String>,
    pub(crate) unbound_imports: Vec<String>,
    pub(crate) static_context: bool,
    pub(crate) instance_initializer_context: bool,
    pub(crate) official_n: bool,
    pub(crate) transfer_targets: TransferTargets,
    anonymous: Option<Rc<RefCell<AnonymousDeclarations>>>,
    class_body_offset: usize,
}

impl<'a> Parser<'a> {
    pub(crate) fn new(source: &'a str, file_hint: &str) -> Self {
        Self {
            source,
            surrogates: Surrogates::default(),
            pos: 0,
            lexical_error: None,
            file: file_hint.to_string(),
            imports: Vec::new(),
            unbound_imports: Vec::new(),
            static_context: false,
            instance_initializer_context: false,
            official_n: false,
            transfer_targets: TransferTargets::None,
            anonymous: None,
            class_body_offset: 0,
        }
    }

    pub(crate) fn with_surrogates(mut self, surrogates: Surrogates<'a>) -> Self {
        self.surrogates = surrogates;
        self
    }

    pub(crate) fn body_fragment(&self, source: &'a str, offset: usize) -> Self {
        let mut fragment =
            Self::new(source, &self.file).with_surrogates(self.surrogates.subspan(offset));
        fragment.imports.clone_from(&self.imports);
        fragment.official_n = self.official_n;
        fragment.static_context = self.static_context;
        fragment.instance_initializer_context = self.instance_initializer_context;
        fragment.transfer_targets = self.transfer_targets;
        fragment.anonymous = self.anonymous.clone();
        fragment.class_body_offset = self.class_body_offset + offset;
        fragment
    }

    /// Give an interface allocation a source-owned implementation so the
    /// ordinary object allocator and interface binder see the same instance.
    pub(crate) fn anonymous_interface(&mut self, base: JavaType) -> Result<JavaExpr, ParseError> {
        let declarations = self
            .anonymous
            .clone()
            .ok_or_else(|| self.err("anonymous interface requires an enclosing class"))?;
        let JavaType::Class(interface) = base else {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:163:52", None, None)
        };
        let site = self.class_body_offset + self.pos;
        let context = declarations.borrow();
        let mut class = JavaClass {
            source_file: self.file.clone(),
            package: context.package.clone(),
            is_public: false,
            is_final: true,
            is_abstract: false,
            imports: self.imports.clone(),
            has_unbound_imports: context.has_unbound_imports,
            simple_name: format!("{}.{ANONYMOUS_CLASS_PREFIX}{site}>", context.enclosing),
            type_parameters: Vec::new(),
            annotations: Vec::new(),
            fields: Vec::new(),
            record_static_fields: Vec::new(),
            static_initializers: Vec::new(),
            instance_initializers: Vec::new(),
            methods: Vec::new(),
            inner_classes: Vec::new(),
            supertype: None,
            supertype_arguments: Vec::new(),
            interfaces: vec![interface],
            interface_arguments: BTreeMap::new(),
            is_interface: false,
            is_record: false,
            enum_members: None,
        };
        drop(context);
        self.parse_type_body(&mut class)?;
        let name = class.full_name();
        declarations.borrow_mut().classes.insert(site, class);
        Ok(JavaExpr::New {
            java_type: JavaType::Class(name),
            args: Vec::new(),
        })
    }

    fn location(&self, offset: usize) -> (usize, usize) {
        let (mut line, mut col) = (1usize, 1usize);
        let mut previous_cr = false;
        for &b in &self.source.as_bytes()[..offset.min(self.source.len())] {
            previous_cr = java_unicode::advance_position(b, previous_cr, &mut line, &mut col);
        }
        (line, col)
    }

    pub(crate) fn err_at(&self, offset: usize, msg: &str) -> ParseError {
        self.error_at(offset, msg, ParseCause::Grammar)
    }

    pub(crate) fn directive_error(
        &self,
        offset: usize,
        error: normalizer_ir::local::DirectiveError,
    ) -> ParseError {
        let cause = match error {
            normalizer_ir::local::DirectiveError::Syntax(_) => ParseCause::Grammar,
            normalizer_ir::local::DirectiveError::StandardSignature(_) =>
                ParseCause::StandardDirectiveSignature,
        };
        self.error_at(offset, &format!("invalid @normalizer-ir: {error}"), cause)
    }

    pub(crate) fn receiver_write_error(&self, offset: usize) -> ParseError {
        self.error_at(
            offset,
            "this is a receiver value and cannot be assigned or updated",
            ParseCause::ReceiverWrite,
        )
    }

    fn error_at(&self, offset: usize, msg: &str, cause: ParseCause) -> ParseError {
        let (line, col) = self.location(offset);
        ParseError::Syntax {
            file: self.file.clone(),
            line,
            col,
            msg: msg.to_string(),
            cause,
        }
    }

    pub(crate) fn err(&self, msg: &str) -> ParseError {
        self.err_at(self.pos, msg)
    }

    // Class and method fragments are parsed with local offsets. Reattach an
    // error to its original source position at every enclosing slice.
    pub(crate) fn rebase_slice(&self, offset: usize, error: ParseError) -> ParseError {
        let ParseError::Syntax {
            file,
            line,
            col,
            msg,
            cause,
        } = error;
        let (start_line, start_col) = self.location(offset);
        ParseError::Syntax {
            file,
            line: start_line + line - 1,
            col: if line == 1 { start_col + col - 1 } else { col },
            msg,
            cause,
        }
    }

    pub(crate) fn peek(&self) -> Option<u8> {
        self.source.as_bytes().get(self.pos).copied()
    }
    pub(crate) fn peek_at(&self, o: usize) -> Option<u8> {
        self.source.as_bytes().get(self.pos + o).copied()
    }
    pub(crate) fn starts_with(&self, s: &str) -> bool {
        self.source.as_bytes()[self.pos..].starts_with(s.as_bytes())
    }

    /// Leave semantic comments for the statement parser, even when malformed.
    pub(crate) fn local_ir_start(&self) -> Option<usize> {
        let comment = self
            .source
            .as_bytes()
            .get(self.pos..)?
            .strip_prefix(b"/*")?;
        let offset = comment
            .iter()
            .position(|byte| !byte.is_ascii_whitespace())?;
        let rest = comment[offset..].strip_prefix(b"@normalizer-ir")?;
        if rest
            .first()
            .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
        {
            return None;
        }
        Some(self.source.len() - rest.len())
    }

    fn skip_line_comment(&mut self) {
        while let Some(c) = self.peek() {
            self.pos += 1;
            if matches!(c, b'\r' | b'\n') {
                break;
            }
        }
    }

    pub(crate) fn skip_block_comment(&mut self) -> Result<(), ParseError> {
        let start = self.pos;
        self.pos += 2;
        while self.pos + 1 < self.source.len() {
            if self.source.as_bytes()[self.pos] == b'*'
                && self.source.as_bytes()[self.pos + 1] == b'/'
            {
                self.pos += 2;
                return Ok(());
            }
            self.pos += 1;
        }
        self.pos = self.source.len();
        Err(self.err_at(start, "[JAVA-COMMENT] unclosed block comment"))
    }

    pub(crate) fn skip_ws(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c.is_ascii_whitespace() => {
                    self.pos += 1;
                }
                Some(b'/') if self.peek_at(1) == Some(b'/') => {
                    self.skip_line_comment();
                }
                Some(b'/') if self.peek_at(1) == Some(b'*') => {
                    if self.local_ir_start().is_some() {
                        break;
                    }
                    if let Err(error) = self.skip_block_comment() {
                        self.lexical_error = Some(error);
                        break;
                    }
                }
                _ => break,
            }
        }
    }

    pub(crate) fn read_ident(&mut self) -> Option<String> {
        self.skip_ws();
        let start = self.pos;
        match self.peek() {
            Some(c) if c.is_ascii_alphabetic() || c == b'_' || c == b'$' => {
                self.pos += 1;
            }
            _ => return None,
        }
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == b'_' || c == b'$' {
                self.pos += 1;
            } else {
                break;
            }
        }
        Some(self.source[start..self.pos].to_owned())
    }

    pub(crate) fn read_qualified_ident(&mut self) -> Option<String> {
        let mut out = self.read_ident()?;
        loop {
            let save = self.pos;
            if self.eat_char(b'.') {
                if let Some(part) = self.read_ident() {
                    out.push('.');
                    out.push_str(&part);
                    continue;
                }
            }
            self.pos = save;
            break;
        }
        Some(out)
    }

    pub(crate) fn eat_char(&mut self, c: u8) -> bool {
        self.skip_ws();
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    pub(crate) fn require_delimiter(
        &mut self,
        token: u8,
        expected: &str,
    ) -> Result<(), ParseError> {
        if self.eat_char(token) {
            return Ok(());
        }
        Err(self.err(expected))
    }

    pub(crate) fn require_semicolon(&mut self, position: &str) -> Result<(), ParseError> {
        if self.eat_char(b';') {
            return Ok(());
        }
        Err(self.err(&format!("[JAVA-SEMICOLON] expected ';' after {position}")))
    }

    pub(crate) fn eat_keyword(&mut self, kw: &str) -> bool {
        self.skip_ws();
        if !self.starts_with(kw) {
            return false;
        }
        let next_pos = self.pos + kw.len();
        let after = self.source.as_bytes().get(next_pos).copied();
        match after {
            Some(c) if c.is_ascii_alphanumeric() || c == b'_' || c == b'$' => false,
            _ => {
                self.pos = next_pos;
                true
            }
        }
    }

    fn skip_quoted(&mut self, delimiter: u8) {
        self.pos += 1;
        while let Some(c) = self.peek() {
            self.pos += 1;
            match c {
                b'\\' if self.peek().is_some() => self.pos += 1,
                c if c == delimiter => break,
                _ => {}
            }
        }
    }

    pub(crate) fn skip_balanced_braces(&mut self) -> Result<&'a str, ParseError> {
        self.require_delimiter(b'{', "expected '{'")?;
        self.skip_balanced_body(b'{', b'}', "unclosed '{'")
    }

    // The caller has consumed the ASCII opener in the decoded source.
    pub(crate) fn skip_balanced_body(
        &mut self,
        opening: u8,
        closing: u8,
        unclosed: &str,
    ) -> Result<&'a str, ParseError> {
        let start = self.pos;
        let mut depth = 1i32;
        while let Some(c) = self.peek() {
            match c {
                c if c == opening => {
                    depth += 1;
                    self.pos += 1;
                }
                c if c == closing => {
                    depth -= 1;
                    if depth == 0 {
                        let body = &self.source[start..self.pos];
                        self.pos += 1;
                        return Ok(body);
                    }
                    self.pos += 1;
                }
                b'"' if self.starts_with("\"\"\"") => self.scan_text_block(|_| {})?,
                b'"' | b'\'' => self.skip_quoted(c),
                b'/' if self.peek_at(1) == Some(b'/') => self.skip_line_comment(),
                b'/' if self.peek_at(1) == Some(b'*') => self.skip_block_comment()?,
                _ => self.pos += 1,
            }
        }
        Err(self.err(unclosed))
    }

    fn parse_class_hierarchy(
        &mut self,
        is_interface: bool,
    ) -> Result<
        (
            Option<String>,
            Vec<JavaType>,
            Vec<String>,
            BTreeMap<String, Vec<JavaType>>,
        ),
        ParseError,
    > {
        let (supertype, supertype_arguments) = if !is_interface && self.eat_keyword("extends") {
            match parse_type(self) {
                Some(JavaType::Class(name)) => (Some(name), Vec::new()),
                Some(JavaType::Generic(name, arguments))
                    if ({
                        normalizer_feedback::expect_condition(!arguments.is_empty(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:479:61");
                        true
                    }) =>
                {
                    (Some(name), arguments)
                }
                _ => return Err(self.err("expected a declared superclass type")),
            }
        } else {
            (None, Vec::new())
        };
        let interfaces_keyword = if is_interface {
            "extends"
        } else {
            "implements"
        };
        let mut interfaces = Vec::new();
        let mut interface_arguments = std::collections::BTreeMap::new();
        if self.eat_keyword(interfaces_keyword) {
            loop {
                let (name, arguments) = match parse_type(self) {
                    Some(JavaType::Class(name)) => (name, Vec::new()),
                    Some(JavaType::Generic(name, args)) => (name, args),
                    _ => return Err(self.err("expected declared interface type")),
                };
                if interface_arguments
                    .insert(name.clone(), arguments)
                    .is_some()
                {
                    return Err(self.err("duplicate interface in class hierarchy"));
                }
                interfaces.push(name);
                if !self.eat_char(b',') {
                    break;
                }
            }
        }
        Ok((
            supertype,
            supertype_arguments,
            interfaces,
            interface_arguments,
        ))
    }

    fn parse_type_parameters(&mut self) -> Result<Vec<String>, ParseError> {
        if !self.eat_char(b'<') {
            return Ok(Vec::new());
        }
        let mut parameters = Vec::new();
        loop {
            let name_at = self.pos;
            let name = self
                .read_ident()
                .filter(|name| !is_reserved_identifier(name))
                .ok_or_else(|| {
                    self.err_at(name_at, "[JAVA-TYPE-PARAMETERS] expected a parameter name")
                })?;
            if parameters.contains(&name) {
                return Err(self.err_at(name_at, "[JAVA-TYPE-PARAMETERS] duplicate type parameter"));
            }
            parameters.push(name);
            if self.eat_char(b'>') {
                return Ok(parameters);
            }
            self.require_delimiter(
                b',',
                "[JAVA-TYPE-PARAMETERS] expected ',' or '>' after unbounded type parameter",
            )?;
        }
    }

    pub(crate) fn read_annotations(&mut self) -> Result<Vec<AnnotationRef>, ParseError> {
        let mut out = Vec::new();
        loop {
            self.skip_ws();
            if self.peek() != Some(b'@') {
                break;
            }
            self.pos += 1;
            let name = self
                .read_qualified_ident()
                .ok_or_else(|| self.err("expected annotation name"))?;
            self.skip_ws();
            let (has_arguments, warning_literals) = if self.peek() == Some(b'(') {
                self.pos += 1;
                let inner = self.skip_balanced_body(b'(', b')', "unclosed '('")?;
                let mut contents = Parser::new(inner, &self.file);
                contents.skip_ws();
                let present = contents.peek().is_some();
                let warnings = matches!(
                    name.as_str(),
                    "SuppressWarnings" | "java.lang.SuppressWarnings"
                ) && contents.warning_annotation_literals();
                (present, warnings)
            } else {
                (false, false)
            };
            out.push(AnnotationRef {
                name,
                has_arguments,
                warning_literals,
                host_binding: None,
            });
        }
        Ok(out)
    }

    fn warning_annotation_literals(&mut self) -> bool {
        if ({ normalizer_feedback::expect_condition(self.eat_keyword("value"), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:580:12"); false }) && normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:580:41", None, None) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:580:62", None, None) }
        let array = self.eat_char(b'{');
        while ({ normalizer_feedback::expect_condition(!array, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:584:15"); true }) || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:584:25", None, None) {
            self.skip_ws();
            if ({ normalizer_feedback::expect_condition(self.peek() != Some(b'"'), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:586:16"); false }) || ({ normalizer_feedback::expect_condition(self.read_string_literal().is_err(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:586:45"); false }) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:586:81", None, None) }
            if { normalizer_feedback::expect_condition(!array, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:589:16"); true } {
                break;
            }
            { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: d299060b0:packages/normalizer/crates/simulator-parser/src/parser.rs:586:13", None, None) }
        }
        self.skip_ws();
        self.peek().is_none()
    }

    fn parse_program(&mut self) -> Result<JavaProgram, ParseError> {
        let mut classes = Vec::new();

        self.skip_ws();
        let package = if self.eat_keyword("package") {
            let name = self
                .read_qualified_ident()
                .filter(|name| !name.split('.').any(is_reserved_identifier))
                .ok_or_else(|| self.err("[JAVA-PACKAGE] expected a qualified package name"))?;
            self.require_delimiter(b';', "[JAVA-PACKAGE] expected semicolon")?;
            name
        } else {
            String::new()
        };

        // Parse all forms before source admission decides whether they
        // can be bound in the closed analysis project.
        while self.eat_keyword("import") {
            let is_static = self.eat_keyword("static");
            let name = self
                .read_qualified_ident()
                .ok_or_else(|| self.err("[JAVA-IMPORT] expected a qualified import name"))?;
            let wildcard = if self.eat_char(b'.') {
                self.require_delimiter(b'*', "[JAVA-IMPORT] expected wildcard after trailing dot")?;
                true
            } else {
                false
            };
            if !wildcard && !name.contains('.') {
                return Err(self.err("[JAVA-IMPORT] expected a qualified import name"));
            }
            self.require_delimiter(b';', "[JAVA-IMPORT] expected semicolon")?;
            if is_static || wildcard {
                let prefix = if is_static { "static " } else { "" };
                let suffix = if wildcard { ".*" } else { "" };
                self.unbound_imports.push(format!("{prefix}{name}{suffix}"));
            } else {
                self.imports.push(name);
            }
        }

        loop {
            self.skip_ws();
            if self.peek().is_none() {
                break;
            }
            if !self.eat_char(b';') {
                classes.push(self.parse_class(&package)?);
            }
        }

        let imports = SourceImports {
            source_file: self.file.to_owned(),
            package,
            explicit: std::mem::take(&mut self.imports),
            unbound: std::mem::take(&mut self.unbound_imports),
        };
        Ok(JavaProgram {
            classes,
            import_units: vec![imports],
        })
    }

    fn take_class_kind(&mut self) -> Result<Option<bool>, ParseError> {
        if self.eat_keyword("class") {
            Ok(Some(false))
        } else if self.eat_keyword("interface") {
            Ok(Some(true))
        } else {
            Ok(None)
        }
    }

    fn parse_record_components(&mut self) -> Result<Vec<JavaField>, ParseError> {
        self.require_delimiter(b'(', "[JAVA-RECORD] expected component header")?;
        let mut components = Vec::new();
        let mut names = std::collections::BTreeSet::new();
        if self.eat_char(b')') {
            return Ok(components);
        }
        loop {
            let ty = parse_type(self)
                .ok_or_else(|| self.err("[JAVA-RECORD] expected component type"))?;
            let name = self
                .read_ident()
                .ok_or_else(|| self.err("[JAVA-RECORD] expected component name"))?;
            if is_reserved_identifier(&name)
                || matches!(
                    name.as_str(),
                    "clone"
                        | "finalize"
                        | "getClass"
                        | "hashCode"
                        | "notify"
                        | "notifyAll"
                        | "toString"
                        | "wait"
                )
                || !names.insert(name.clone())
            {
                return Err(self.err("[JAVA-RECORD] invalid or repeated component name"));
            }
            components.push(JavaField {
                name,
                java_type: ty,
                is_static: false,
                is_final: true,
                is_public: false,
                is_private: true,
                annotations: Vec::new(),
                initializer: None,
            });
            if self.eat_char(b')') {
                return Ok(components);
            }
            self.require_delimiter(b',', "[JAVA-RECORD] expected component separator")?;
        }
    }

    fn parse_type_declaration_name(&mut self, owner: Option<&str>) -> Result<String, ParseError> {
        self.skip_ws();
        let at = self.pos;
        let name = self.read_ident().ok_or_else(|| {
            self.err_at(
                at,
                if owner.is_some() {
                    "expected nested class name"
                } else {
                    "expected class name"
                },
            )
        })?;
        if is_reserved_identifier(&name) {
            let qualified = owner.map_or_else(|| name.clone(), |owner| format!("{owner}.{name}"));
            return Err(self.err_at(
                at,
                &format!(
                "[JAVA-RESERVED-TYPE-NAME] {qualified}: reserved keyword used as a Java type name"
            ),
            ));
        }
        Ok(name)
    }

    fn parse_class(&mut self, package: &str) -> Result<JavaClass, ParseError> {
        let annotations = self.read_annotations()?;
        let modifiers = [
            "public",
            "private",
            "protected",
            "static",
            "final",
            "abstract",
            "sealed",
            "strictfp",
        ];
        let mut seen = std::collections::BTreeSet::new();
        while let Some(&keyword) = modifiers.iter().find(|keyword| self.eat_keyword(keyword)) {
            if matches!(keyword, "private" | "protected" | "static") || !seen.insert(keyword) {
                return Err(
                    self.err("[JAVA-TYPE-MODIFIER] invalid or repeated top-level type modifier")
                );
            }
        }
        let is_record = self.eat_keyword("record");
        let is_enum = !is_record && self.eat_keyword("enum");
        let is_interface = if is_record || is_enum {
            false
        } else {
            self.take_class_kind()?
                .ok_or_else(|| self.err("expected class or interface declaration"))?
        };
        let is_abstract = seen.contains("abstract");
        if is_abstract
            && (({
                normalizer_feedback::expect_condition(is_record, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:776:28");
                false
            }) || ({
                normalizer_feedback::expect_condition(is_enum, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:776:41");
                false
            }) || ({
                normalizer_feedback::expect_condition(seen.contains("final"), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:776:52");
                false
            }))
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:776:76", None, None)
        }

        let simple_name = self.parse_type_declaration_name(None)?;

        let type_parameters = self.parse_type_parameters()?;

        let fields = if is_record {
            self.parse_record_components()?
        } else {
            Vec::new()
        };
        let (supertype, supertype_arguments, interfaces, interface_arguments) =
            self.parse_class_hierarchy(is_interface)?;
        let mut class = JavaClass {
            source_file: self.file.clone(),
            package: package.to_owned(),
            is_public: seen.contains("public"),
            is_final: is_enum || seen.contains("final"),
            is_abstract,
            imports: self.imports.clone(),
            has_unbound_imports: !self.unbound_imports.is_empty(),
            simple_name,
            type_parameters,
            annotations,
            fields,
            record_static_fields: Vec::new(),
            static_initializers: Vec::new(),
            instance_initializers: Vec::new(),
            methods: Vec::new(),
            inner_classes: Vec::new(),
            supertype,
            supertype_arguments,
            interfaces,
            interface_arguments,
            is_interface,
            is_record,
            enum_members: is_enum.then(Vec::new),
        };

        if is_enum
            && (({
                normalizer_feedback::expect_condition(!class.type_parameters.is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:817:24");
                false
            }) || ({
                normalizer_feedback::expect_condition(class.supertype.is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:817:61");
                false
            }) || ({
                normalizer_feedback::expect_condition(!class.interfaces.is_empty(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:818:16");
                false
            }) || ({
                normalizer_feedback::expect_condition(seen.iter().any(|&word| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:818:72", None, None)), false, "coverage blind spot: d299060b0:packages/normalizer/crates/simulator-parser/src/parser.rs:805:206");
                false
            }))
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:819:9", None, None)
        }
        self.parse_type_body(&mut class)?;
        Ok(class)
    }

    fn parse_type_body(&mut self, class: &mut JavaClass) -> Result<(), ParseError> {
        if class.is_record && class.supertype.is_some() {
            return Err(self.err("[JAVA-RECORD] a record cannot extend a class"));
        }
        if let Some(members) = &mut class.enum_members {
            self.require_delimiter(b'{', "[JAVA-ENUM] expected enum body")?;
            let mut seen = std::collections::BTreeSet::new();
            while {
                normalizer_feedback::expect_condition(!self.eat_char(b'}'), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:833:19");
                true
            } {
                if self.eat_char(b';') {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:834:40", None, None)
                }
                let member = self
                    .read_ident()
                    .filter(|name| !is_reserved_identifier(name))
                    .ok_or_else(|| self.err("[JAVA-ENUM] expected enum constant name"))?;
                if !seen.insert(member.clone()) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:841:49", None, None)
                }
                members.push(member);
                if !self.eat_char(b',') {
                    let diagnostic = if self.eat_char(b';') {
                        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:846:61", None, None)
                    } else {
                        "[JAVA-ENUM] enum constant arguments and bodies require analysis support"
                    };
                    self.require_delimiter(b'}', diagnostic)?;
                    break;
                }
            }
            return Ok(());
        }
        self.skip_ws();
        let body_at = self.pos + 1;
        let body_text = self.skip_balanced_braces()?;
        let component_count = class.fields.len();
        parse_class_body(
            body_text,
            class,
            &self.file,
            self.surrogates.subspan(body_at),
        )
        .map_err(|error| self.rebase_slice(body_at, error))?;
        if !class.instance_initializers.is_empty()
            && ({
                normalizer_feedback::expect_condition(!class.methods.iter().any(JavaMethod::is_constructor), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:869:16");
                false
            })
        {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:870:9", None, None)
        }
        if class.is_record {
            if class.fields.len() != component_count {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:898:54", None, None)
            }
            for method in &class.methods {
                if method.is_native {
                    return Err(self.err_at(
                        body_at,
                        "[JAVA-RECORD] a record cannot declare a native method",
                    ));
                }
                if method.params.is_empty()
                    && class.fields.iter().any(|field| field.name == method.name)
                    && (!method.is_public
                        || method.is_private
                        || method.is_static
                        || !method.type_parameters.is_empty()
                        || !method.throws.is_empty()
                        || method.body.is_none())
                {
                    return Err(self.err_at(
                        body_at,
                        "[JAVA-RECORD-ACCESSOR] expected a public instance accessor with no throws or type parameters",
                    ));
                }
            }
            if !class.interfaces.is_empty() {
                // Interface dispatch requires a callable member. Materialize
                // the compiler-declared accessors using ordinary field reads.
                for component in &class.fields {
                    if class.methods.iter().any(|method| { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:930:58", None, None) }) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:934:24", None, None) }
                    class.methods.push(JavaMethod {
                        name: component.name.clone(),
                        return_type: component.java_type.clone(),
                        params: Vec::new(),
                        type_parameters: Vec::new(),
                        param_annotations: Default::default(),
                        final_params: Default::default(),
                        variable_arity: false,
                        throws: Vec::new(),
                        is_static: false,
                        is_constructor: false,
                        is_default: false,
                        is_abstract: false,
                        is_public: true,
                        is_private: false,
                        is_native: false,
                        annotations: Vec::new(),
                        body: Some(vec![JavaStatement::Return(Some(JavaExpr::FieldAccess {
                            target: Box::new(JavaExpr::Ident("this".into())),
                            field: component.name.clone(),
                        }))]),
                    });
                }
            }
        }

        Ok(())
    }
}

fn parse_throws(p: &mut Parser<'_>) -> Result<Vec<String>, ParseError> {
    if !p.eat_keyword("throws") {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    loop {
        p.skip_ws();
        names.push(
            p.read_qualified_ident()
                .ok_or_else(|| p.err("expected exception type after throws"))?,
        );
        p.skip_ws();
        if !p.eat_char(b',') {
            break;
        }
    }
    Ok(names)
}

/// Whether a token cannot serve as an ordinary Java identifier. Contextual
/// keywords are not blanket reserved; literals and the single underscore are.
pub(super) fn is_reserved_identifier(name: &str) -> bool {
    matches!(
        name,
        "_" | "abstract"
            | "assert"
            | "boolean"
            | "break"
            | "byte"
            | "case"
            | "catch"
            | "char"
            | "class"
            | "const"
            | "continue"
            | "default"
            | "do"
            | "double"
            | "else"
            | "enum"
            | "extends"
            | "final"
            | "finally"
            | "float"
            | "for"
            | "goto"
            | "if"
            | "implements"
            | "import"
            | "instanceof"
            | "int"
            | "interface"
            | "long"
            | "native"
            | "new"
            | "package"
            | "private"
            | "protected"
            | "public"
            | "return"
            | "short"
            | "static"
            | "strictfp"
            | "super"
            | "switch"
            | "synchronized"
            | "this"
            | "throw"
            | "throws"
            | "transient"
            | "try"
            | "void"
            | "volatile"
            | "while"
            | "true"
            | "false"
            | "null"
    )
}

// Syntax check for the compact form's implicit final stores. The early
// construction checker validates the parameter expressions and all paths.
fn compact_record_body(body: &[JavaStatement]) -> bool {
    body.iter().all(|statement| match statement {
        JavaStatement::Assign {
            target: JavaExpr::Ident(_),
            ..
        }
        | JavaStatement::VarDecl { .. }
        | JavaStatement::Throw(_) => true,
        JavaStatement::If {
            then_block,
            else_block,
            ..
        } => {
            compact_record_body(then_block)
                && else_block
                    .as_ref()
                    .is_none_or(|body| compact_record_body(body))
        }
        JavaStatement::Block(body) => compact_record_body(body),
        _ => false,
    })
}

// This is the syntactic abrupt-completion rule, not a proof that a test
// will be true. An always-throwing compact constructor has no implicit stores.
fn compact_can_complete(body: &[JavaStatement]) -> bool {
    body.iter().all(|statement| match statement {
        JavaStatement::Throw(_) => false,
        JavaStatement::If {
            then_block,
            else_block,
            ..
        } => {
            compact_can_complete(then_block)
                || else_block
                    .as_ref()
                    .is_none_or(|body| compact_can_complete(body))
        }
        JavaStatement::Block(body) => compact_can_complete(body),
        _ => true,
    })
}

fn parse_class_body(
    body: &str,
    class: &mut JavaClass,
    file: &str,
    surrogates: Surrogates<'_>,
) -> Result<(), ParseError> {
    let mut p = Parser::new(body, file).with_surrogates(surrogates);
    // Source admission separately rejects project declarations shadowing N.
    p.official_n = class.imports_normalizer_intrinsics();
    p.imports.clone_from(&class.imports);
    let anonymous = Rc::new(RefCell::new(AnonymousDeclarations {
        enclosing: class.simple_name.clone(),
        package: class.package.clone(),
        has_unbound_imports: class.has_unbound_imports,
        classes: BTreeMap::new(),
    }));
    p.anonymous = Some(anonymous.clone());

    loop {
        p.skip_ws();
        if p.peek().is_none() {
            break;
        }

        let annotations = p.read_annotations()?;

        let mut is_static = false;
        let mut is_final = false;
        let mut is_native = false;
        let mut is_default = false;
        let mut is_abstract = false;
        let mut nonpublic_at = None;
        let mut is_public = false;
        let mut is_private = false;
        let mut native_modifier_conflict = false;
        let mut synchronized_at = None;
        loop {
            p.skip_ws();
            if p.eat_keyword("public") {
                is_public = true;
                continue;
            }
            if p.eat_keyword("private") {
                is_private = true;
                nonpublic_at = Some(p.pos);
                continue;
            }
            if p.eat_keyword("protected") {
                nonpublic_at = Some(p.pos);
                continue;
            }
            let modifier_at = p.pos;
            if p.eat_keyword("synchronized") {
                synchronized_at = Some(modifier_at);
                continue;
            }
            if p.eat_keyword("default") {
                if is_default {
                    return Err(p.err("[JAVA-DECLARATION-DEFAULT] duplicate default modifier"));
                }
                is_default = true;
                continue;
            }
            if p.eat_keyword("abstract") {
                if is_abstract {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1156:32", None, None)
                }
                is_abstract = true;
                native_modifier_conflict = true;
                continue;
            }
            if p.eat_keyword("strictfp") || p.eat_keyword("transient") {
                native_modifier_conflict = true;
                continue;
            }
            if p.eat_keyword("native") {
                if is_native {
                    return Err(p.err("[JAVA-NATIVE-DECLARATION] duplicate native modifier"));
                }
                is_native = true;
                continue;
            }
            if p.eat_keyword("static") {
                is_static = true;
                continue;
            }
            if p.eat_keyword("final") {
                is_final = true;
                continue;
            }
            break;
        }

        p.skip_ws();
        if let Some(at) = synchronized_at.filter(|_| !is_native) {
            return Err(p.err_at(
                at,
                "[JAVA-MONITOR] synchronized method requires explicit preprocessing",
            ));
        }
        let nested_is_record = p.eat_keyword("record");
        let nested_is_enum = !nested_is_record && p.eat_keyword("enum");
        let nested_is_interface = if nested_is_record
            || ({
                normalizer_feedback::expect_condition(nested_is_enum, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1194:58");
                false
            }) {
            Some(false)
        } else {
            p.take_class_kind()?
        };
        if let Some(nested_is_interface) = nested_is_interface {
            if ({ normalizer_feedback::expect_condition(is_abstract, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1200:16"); false }) && normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1200:31", None, None) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1200:80", None, None) }
            if is_default {
                return Err(p.err(
                    "[JAVA-DECLARATION-DEFAULT] only instance interface methods may be default",
                ));
            }
            if is_native {
                return Err(p.err("[JAVA-NATIVE-DECLARATION] a nested type cannot be native"));
            }
            if class.is_record && !(({ normalizer_feedback::expect_condition(is_static, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1211:37"); true }) || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1211:50", None, None) || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1211:70", None, None) || normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1211:88", None, None)) { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1211:109", None, None) }
            let nested_simple = p.parse_type_declaration_name(Some(class.simple_name()))?;
            let type_parameters = p.parse_type_parameters()?;
            let fields = if nested_is_record {
                p.parse_record_components()?
            } else {
                Vec::new()
            };
            let (supertype, supertype_arguments, interfaces, interface_arguments) =
                p.parse_class_hierarchy(nested_is_interface)?;
            let mut nested_class = JavaClass {
                source_file: file.to_owned(),
                package: class.package.clone(),
                is_public,
                is_final: is_final || nested_is_enum,
                is_abstract,
                imports: class.imports.clone(),
                has_unbound_imports: class.has_unbound_imports,
                simple_name: format!("{}.{}", class.simple_name, nested_simple),
                type_parameters,
                annotations: annotations.clone(),
                fields,
                record_static_fields: Vec::new(),
                static_initializers: Vec::new(),
                instance_initializers: Vec::new(),
                methods: Vec::new(),
                inner_classes: Vec::new(),
                supertype,
                supertype_arguments,
                interfaces,
                interface_arguments,
                is_interface: nested_is_interface,
                is_record: nested_is_record,
                enum_members: nested_is_enum.then(Vec::new),
            };
            if ({ normalizer_feedback::expect_condition(nested_is_enum, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1248:16"); false }) && normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1248:34", None, None)
            { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1250:13", None, None) }
            p.parse_type_body(&mut nested_class)?;
            class.inner_classes.push(nested_class);
            continue;
        }

        if p.peek() == Some(b'{') {
            if is_final
                || is_native
                || is_default
                || ({
                    normalizer_feedback::expect_condition(is_public, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1262:20");
                    false
                })
                || ({
                    normalizer_feedback::expect_condition(nonpublic_at.is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1263:20");
                    false
                })
                || native_modifier_conflict
                || !annotations.is_empty()
                || class.is_interface
                || (class.is_record
                    && ({
                        normalizer_feedback::expect_condition(!is_static, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1267:40");
                        false
                    }))
            {
                return Err(p.err("[INITIALIZER-BLOCK-UNSUPPORTED] expected a standalone static initialization block"));
            }
            let body_at = p.pos + 1;
            let text = p.skip_balanced_braces()?;
            let context = if is_static {
                crate::body_parser::BodyContext::Static
            } else {
                crate::body_parser::BodyContext::InstanceInitializer
            };
            let body =
                crate::body_parser::parse_method_body_text(p.body_fragment(text, body_at), context)
                    .map_err(|error| p.rebase_slice(body_at, error))?;
            let blocks = if is_static {
                &mut class.static_initializers
            } else {
                &mut class.instance_initializers
            };
            blocks.push((class.fields.len(), body));
            continue;
        }

        let save = p.pos;
        let first_ident = p.read_qualified_ident();

        if let Some(first) = first_ident.clone() {
            p.skip_ws();
            let constructor_simple_name = match class.simple_name.rsplit_once('.') {
                Some((_, nested)) => nested,
                None => class.simple_name.as_str(),
            };
            let compact = class.is_record && p.peek() == Some(b'{');
            if (p.peek() == Some(b'(') || compact) && first == constructor_simple_name {
                if class.is_interface() {
                    return Err(p.err_at(
                        save,
                        "[JAVA-CONSTRUCTOR] interface cannot declare a constructor",
                    ));
                }
                if is_default {
                    return Err(p.err("[JAVA-DECLARATION-DEFAULT] constructor cannot be default"));
                }
                if is_native {
                    return Err(p.err("[JAVA-NATIVE-DECLARATION] constructor cannot be native"));
                }
                if is_static || is_final || native_modifier_conflict {
                    return Err(p.err("[JAVA-CONSTRUCTOR] invalid constructor modifier"));
                }
                let (params, param_annotations, final_params, variable_arity) = if compact {
                    (
                        class
                            .fields
                            .iter()
                            .map(|field| (field.java_type.clone(), field.name.clone()))
                            .collect(),
                        std::collections::BTreeMap::new(),
                        std::collections::BTreeSet::new(),
                        false,
                    )
                } else {
                    parse_params(&mut p)?
                };
                p.skip_ws();
                let throws = parse_throws(&mut p)?;
                p.skip_ws();
                let mut body = if p.peek() == Some(b'{') {
                    let body_at = p.pos + 1;
                    let text = p.skip_balanced_braces()?;
                    Some(
                        crate::body_parser::parse_constructor_body_text(
                            p.body_fragment(text, body_at),
                            class.supertype.is_none(),
                        )
                        .map_err(|error| p.rebase_slice(body_at, error))?,
                    )
                } else {
                    return Err(p.err("[JAVA-CONSTRUCTOR] expected constructor body"));
                };
                if compact {
                    let statements = body
                        .as_mut()
                        .expect_invariant("constructor body was parsed");
                    if !compact_record_body(statements) {
                        return Err(p.err_at(save,
                            "[JAVA-RECORD] compact construction cannot assign a component field or return explicitly; keep only the admitted parameter program"));
                    }
                    // Java assigns the final components from the resulting
                    // parameter slots, in header order, after the compact body.
                    // These are executable stores; the frontend runs none.
                    if compact_can_complete(statements) {
                        statements.extend(record_component_stores(&params));
                    }
                }
                class.methods.push(JavaMethod {
                    type_parameters: Vec::new(),
                    throws,
                    name: first,
                    params,
                    param_annotations,
                    final_params,
                    variable_arity,
                    return_type: JavaType::Void,
                    is_static: false,
                    is_constructor: true,
                    is_default: false,
                    is_abstract: false,
                    is_public,
                    is_private,
                    is_native: false,
                    annotations: annotations.clone(),
                    body,
                });

                continue;
            }
        }

        p.pos = save;
        let type_parameters = p.parse_type_parameters()?;
        let java_type = match parse_type(&mut p) {
            Some(t) => t,
            None => {
                return Err(p.err("[MEMBER-TYPE-UNPARSED] cannot discard an unparsed class member"))
            }
        };

        p.skip_ws();
        let member_at = p.pos;
        let member_name = p
            .read_ident()
            .ok_or_else(|| p.err("[MEMBER-NAME-UNPARSED] expected member name"))?;

        p.skip_ws();
        if p.peek() == Some(b'(') {
            if is_reserved_identifier(&member_name) {
                return Err(p.err_at(member_at, &format!("[JAVA-RESERVED-METHOD-NAME] {}.{}: reserved keyword used as a Java method name", class.full_name(), member_name)));
            }
            if is_default
                && (!class.is_interface()
                    || is_static
                    || is_final
                    || is_native
                    || nonpublic_at.is_some()
                    || native_modifier_conflict)
            {
                return Err(p.err(
                    "[JAVA-DECLARATION-DEFAULT] expected a nonstatic public interface method",
                ));
            }
            if is_native && class.is_interface() {
                return Err(p.err("[JAVA-NATIVE-DECLARATION] interface method cannot be native"));
            }
            if is_native && native_modifier_conflict {
                return Err(p.err("[JAVA-NATIVE-DECLARATION] incompatible native method modifier"));
            }
            let (params, param_annotations, final_params, variable_arity) = parse_params(&mut p)?;
            p.skip_ws();
            let throws = parse_throws(&mut p)?;
            p.skip_ws();
            let default_at = p.pos;
            if p.eat_keyword("default") {
                if is_native {
                    return Err(p.err_at(
                        default_at,
                        "[JAVA-NATIVE-DECLARATION] native method cannot have a default value",
                    ));
                }
                return Err(p.err_at(default_at, "[JAVA-DECLARATION-DEFAULT] method default value requires explicit preprocessing"));
            }
            p.skip_ws();
            let body = if is_native {
                if !p.eat_char(b';') {
                    return Err(p.err("[JAVA-NATIVE-DECLARATION] native method requires a semicolon, not a method body"));
                }
                None
            } else if p.peek() == Some(b'{') {
                let body_at = p.pos + 1;
                let text = p.skip_balanced_braces()?;
                Some(
                    crate::body_parser::parse_method_body_text(
                        p.body_fragment(text, body_at),
                        if is_static {
                            crate::body_parser::BodyContext::Static
                        } else {
                            crate::body_parser::BodyContext::InstanceMethod
                        },
                    )
                    .map_err(|error| p.rebase_slice(body_at, error))?,
                )
            } else {
                p.require_semicolon("bodyless method declaration")?;
                None
            };
            if is_default && body.is_none() {
                return Err(p.err("[JAVA-DECLARATION-DEFAULT] default method requires a body"));
            }
            if is_abstract && ((({ normalizer_feedback::expect_condition(!class.is_abstract, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1466:33"); false }) && normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1466:55", None, None))
                || ({ normalizer_feedback::expect_condition(is_static, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1467:20"); false }) || ({ normalizer_feedback::expect_condition(is_private, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1467:33"); false }) || ({ normalizer_feedback::expect_condition(is_final, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1467:47"); false }) || ({ normalizer_feedback::expect_condition(is_default, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1467:59"); false }) || ({ normalizer_feedback::expect_condition(body.is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1467:73"); false }))
            { normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1468:13", None, None) }
            class.methods.push(JavaMethod {
                type_parameters,
                throws,
                name: member_name,
                params,
                param_annotations,
                final_params,
                variable_arity,
                return_type: java_type,
                is_static,
                is_constructor: false,
                is_default,
                is_abstract,
                is_public,
                is_private,
                is_native,
                annotations,
                body,
            });
        } else {
            if !type_parameters.is_empty() {
                return Err(
                    p.err("[JAVA-TYPE-PARAMETERS] type parameters require a method declaration")
                );
            }
            if is_default {
                return Err(p.err("[JAVA-DECLARATION-DEFAULT] field cannot be default"));
            }
            if is_abstract {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1499:28", None, None)
            }
            if is_native {
                return Err(p.err("[JAVA-NATIVE-DECLARATION] field cannot be native"));
            }
            if class.is_interface
                && (({
                    normalizer_feedback::expect_condition(nonpublic_at.is_some(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1505:39");
                    false
                }) || ({
                    normalizer_feedback::expect_condition(native_modifier_conflict, false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1505:65");
                    false
                }))
            {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1505:91", None, None)
            }
            if is_reserved_identifier(&member_name) {
                return Err(p.err_at(
                    member_at,
                    "[JAVA-RESERVED-FIELD-NAME] reserved keyword used as a Java field name",
                ));
            }
            p.skip_ws();
            // Interface fields are implicitly public static final.
            let field_is_static = is_static || class.is_interface;
            let field_is_final = is_final || class.is_interface;

            let initializer = if p.eat_char(b'=') {
                p.static_context = field_is_static;
                let value = p.parse_initializer_expr(&java_type)?;
                p.static_context = false;
                Some(value)
            } else {
                None
            };
            p.require_semicolon("field declaration")?;
            let field = JavaField {
                name: member_name,
                java_type,
                is_static: field_is_static,
                is_final: field_is_final,
                is_public: is_public || class.is_interface,
                is_private,
                annotations,
                initializer,
            };
            if class.is_record
                && ({
                    normalizer_feedback::expect_condition(field.is_static, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1541:20");
                    true
                })
                && ({
                    normalizer_feedback::expect_condition(field.is_final, true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/parser.rs:1542:20");
                    true
                })
                && matches!(&field.java_type, JavaType::Primitive(name) if ({ normalizer_feedback::expect_condition(name == "int", true, "coverage blind spot: d299060b0:packages/normalizer/crates/simulator-parser/src/parser.rs:1467:76"); true }))
            {
                class.record_static_fields.push(field);
            } else {
                class.fields.push(field);
            }
        }
    }

    class
        .inner_classes
        .extend(std::mem::take(&mut anonymous.borrow_mut().classes).into_values());
    Ok(())
}

pub(crate) fn parse_type(p: &mut Parser) -> Option<JavaType> {
    p.skip_ws();
    if p.eat_keyword("void") {
        return Some(JavaType::Void);
    }
    let ty = parse_type_atom(p, false)?;
    parse_array_type_suffix(p, ty)
}

// Empty dimension pairs in type/declarator syntax are distinct from the
// sized dimensions consumed by the array creation expression.
pub(crate) fn parse_array_type_suffix(p: &mut Parser, mut ty: JavaType) -> Option<JavaType> {
    while p.eat_char(b'[') {
        if !p.eat_char(b']') {
            return None;
        }
        ty = JavaType::Array(Box::new(ty));
    }
    Some(ty)
}

pub(crate) fn parse_creation_type(p: &mut Parser) -> Option<JavaType> {
    // In `new T[n]`, the caller consumes the sized dimension. An
    // empty generic list is the diamond only before a constructor call.
    parse_type_atom(p, true)
}

fn parse_type_atom(p: &mut Parser, allow_diamond: bool) -> Option<JavaType> {
    p.skip_ws();
    for prim in [
        "boolean", "byte", "short", "int", "long", "float", "double", "char",
    ] {
        if p.eat_keyword(prim) {
            return Some(JavaType::Primitive(prim.to_owned()));
        }
    }

    let name = p.read_qualified_ident()?;
    if !p.eat_char(b'<') {
        return Some(JavaType::Class(name));
    }
    if allow_diamond && p.eat_char(b'>') {
        p.skip_ws();
        return (p.peek() == Some(b'(')).then(|| JavaType::Generic(name, Vec::new()));
    }

    let mut args = Vec::new();
    loop {
        args.push(parse_type(p)?);
        if !p.eat_char(b',') {
            return p.eat_char(b'>').then(|| JavaType::Generic(name, args));
        }
    }
}

/// A variable-arity formal has an array type and remains distinct at call binding.
type ParsedParameters = (
    Vec<(JavaType, String)>,
    std::collections::BTreeMap<String, Vec<AnnotationRef>>,
    std::collections::BTreeSet<String>,
    bool,
);

fn parse_params(p: &mut Parser<'_>) -> Result<ParsedParameters, ParseError> {
    let invalid = |p: &Parser<'_>, reason: &str| p.err(&format!("[JAVA-PARAMETER] {reason}"));
    p.pos += 1; // Both declaration dispatches have matched the opening parenthesis.
    let mut params = Vec::new();
    let mut annotations = std::collections::BTreeMap::new();
    let mut final_params = std::collections::BTreeSet::new();
    if p.eat_char(b')') {
        return Ok((params, annotations, final_params, false));
    }
    let mut names = std::collections::BTreeSet::new();
    loop {
        let mut attributes = p.read_annotations()?;
        let is_final = p.eat_keyword("final");
        if is_final {
            attributes.extend(p.read_annotations()?);
        }
        let mut ty = parse_type(p)
            .filter(|ty| *ty != JavaType::Void)
            .ok_or_else(|| invalid(p, "expected a parameter type"))?;
        p.skip_ws();
        let variable_arity = p.starts_with("...");
        if variable_arity {
            p.pos += 3;
        }
        p.skip_ws();
        let at = p.pos;
        let name = p
            .read_ident()
            .ok_or_else(|| invalid(p, "expected a parameter name"))?;
        if is_reserved_identifier(&name) || !names.insert(name.clone()) {
            return Err(p.err_at(at, "[JAVA-PARAMETER] reserved or duplicate parameter name"));
        }
        ty = if variable_arity {
            JavaType::Array(Box::new(ty))
        } else {
            parse_array_type_suffix(p, ty)
                .ok_or_else(|| invalid(p, "expected a closing array bracket"))?
        };
        if !attributes.is_empty() {
            annotations.insert(name.clone(), attributes);
        }
        if is_final {
            final_params.insert(name.clone());
        }
        params.push((ty, name));
        if p.eat_char(b')') {
            return Ok((params, annotations, final_params, variable_arity));
        }
        if variable_arity {
            return Err(invalid(p, "varargs must be the final parameter"));
        }
        if !p.eat_char(b',') {
            return Err(invalid(p, "expected a comma or closing parenthesis"));
        }
    }
}
