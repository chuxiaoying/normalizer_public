#!/usr/bin/env python3
"""Fail on reversed dependencies across the CLI, frontends, shared IR or executor."""

from collections import deque
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
MANIFEST = ROOT / "implementation/packages/normalizer/Cargo.toml"
ROLES = {
    "pipeline": "cli",
    "java-frontend": "frontend",
    "normalizer-engine": "engine",
    "simulator-parser": "parser",
    "normalizer-ir": "ir",
    "math": "algebra",
    "normalizer-feedback": "feedback",
}
ALLOWED = {
    "cli": {"frontend", "engine", "ir", "algebra", "parser"},
    "frontend": {"parser", "ir", "algebra"},
    "parser": {"ir", "algebra"},
    "engine": {"ir", "algebra"},
    "ir": {"algebra"},
    "algebra": set(),
    "feedback": set(),
}
# This leaf carries failure evidence only; it cannot depend on a runtime role.
for role in ALLOWED.keys() - {"feedback"}:
    ALLOWED[role].add("feedback")

IMPORT = re.compile(r"""(?:\bfrom\s*|\bimport\s*(?:\(\s*)?)['"]([^'"]+)['"]""")


def cargo_violations(packages):
    names = {package["name"] for package in packages}
    for name in sorted(names ^ ROLES.keys()):
        yield f"missing or unclassified workspace package: {name}"
    graph = {
        package["name"]: {dep["name"] for dep in package["dependencies"]} & names
        for package in packages
    }
    # A frontend can depend on the IR's restricted literal constructors,
    # not directly on the symbolic expression and simplification library.
    for frontend in ("java-frontend", "simulator-parser"):
        if "math" in graph.get(frontend, set()):
            yield f"{frontend} must encode literals through IR, not import symbolic algebra"
    if "simulator-parser" in graph.get("pipeline", set()):
        yield "CLI must go through java-frontend instead of depending directly on simulator-parser"
    for start in sorted(names & ROLES.keys()):
        pending = deque([(start,)])
        seen = {start}
        while pending:
            chain = pending.popleft()
            for child in sorted(graph[chain[-1]]):
                if child not in ROLES:
                    continue
                full_path = (*chain, child)
                if ROLES[child] not in ALLOWED[ROLES[start]]:
                    yield "forbidden workspace dependency: " + " -> ".join(full_path)
                if child not in seen:
                    seen.add(child)
                    pending.append(full_path)


# These are structural tripwires, not a replacement for reviewing IR lowering
# or executing the phase-sensitive CLI tests.
FORBIDDEN_TS_EXECUTION = (
    re.compile(r"\b(?:eval|Function|require)\s*\("),
    re.compile(r"\bimport\s*\("),
    re.compile(r"""['"]NORM-OUT-OF-SOURCE['"]"""),
)


def typescript_violations(tools):
    frontend = (tools / "frontend").resolve()
    scenarios = (tools / "scenarios").resolve()
    diagnostics = (tools / "diagnostics").resolve()
    for directory in (frontend, scenarios):
        for file in sorted(directory.rglob("*.mjs")):
            if "node_modules" in file.relative_to(directory).parts:
                continue
            text = file.read_text(encoding="utf-8")
            for pattern in FORBIDDEN_TS_EXECUTION:
                if pattern.search(text):
                    yield f"frontend execution capability or verdict: {file.name}: {pattern.pattern}"
            for source in IMPORT.findall(text):
                if source.startswith("."):
                    target = (file.parent / source).resolve()
                    if not any(target.is_relative_to(p) for p in (frontend, scenarios, diagnostics)):
                        yield f"frontend cannot depend on CLI or engine transport: {file.name} -> {source}"
                elif source.removeprefix("node:") in {"child_process", "vm", "worker_threads", "module"}:
                    yield f"frontend cannot execute source or launch the engine: {file.name} -> {source}"


def rust_source_violations():
    # Source admission should not even name the downstream emitter. This
    # catches a reversal before shared helper calls become a new evaluator.
    frontend = MANIFEST.parent / "crates/java-frontend/src"
    for file in [frontend / "admission.rs", *sorted((frontend / "admission").rglob("*.rs"))]:
        source = file.read_text(encoding="utf-8")
        if re.search(r"\b(?:crate|super)\s*::\s*lower_to_ir\b", source):
            yield f"static admission cannot depend on IR lowering: {file.relative_to(frontend)}"


def self_test():
    graph = [{"name": name, "dependencies": []} for name in ROLES]
    assert not list(cargo_violations(graph))
    engine = next(item for item in graph if item["name"] == "normalizer-engine")
    algebra = next(item for item in graph if item["name"] == "math")
    engine["dependencies"] = [{"name": "math"}]
    algebra["dependencies"] = [{"name": "simulator-parser"}]
    assert any("normalizer-engine -> math -> simulator-parser" in e for e in cargo_violations(graph))


def main():
    self_test()
    data = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--format-version", "1", "--no-deps",
        "--manifest-path", str(MANIFEST),
    ]))
    problems = list(cargo_violations(data["packages"]))
    problems.extend(typescript_violations(ROOT / "implementation/tools"))
    problems.extend(rust_source_violations())
    for message in problems:
        print(message, file=sys.stderr)
    if problems:
        return 1
    print("Checked CLI, frontend, shared IR and engine dependency directions")
    return 0


if __name__ == "__main__":
    sys.exit(main())
