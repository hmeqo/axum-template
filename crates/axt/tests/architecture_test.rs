//! 分区边界：`domain` 看不到交付层与适配器；存储只在 `app/context.rs` 组装；`infra` 不依赖端点。
//!
//! `use` 语句先展平成叶子路径，`self`/`super` 相对当前模块解析，`//` 注释在匹配前剥掉；
//! 不在 `use` 行里的 `crate::…` 直接按文本查。

use std::{fs, path::Path};

fn rust_sources(root: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut stack = vec![Path::new(root).to_path_buf()];
    while let Some(path) = stack.pop() {
        for entry in fs::read_dir(&path).expect("source directory is readable") {
            let path = entry.expect("directory entry is readable").path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let text = fs::read_to_string(&path).expect("source file is readable");
                out.push((path.display().to_string(), text));
            }
        }
    }
    out
}

fn code_only(source: &str) -> String {
    source
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

fn module_of(path: &str) -> Vec<String> {
    let rel = path.strip_prefix("src/").expect("scanned under src/");
    let rel = rel.strip_suffix(".rs").expect("a Rust file");
    let mut segments: Vec<String> = rel.split('/').map(str::to_owned).collect();
    if segments.last().is_some_and(|s| s == "mod") {
        segments.pop();
    }
    segments
}

fn matching_brace(text: &str, open: usize) -> usize {
    let mut depth = 0;
    for (offset, ch) in text[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return open + offset;
                }
            }
            _ => {}
        }
    }
    panic!("unbalanced braces in a use statement");
}

fn split_top(body: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0;
    let mut current = String::new();
    for ch in body.chars() {
        match ch {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(ch);
    }
    if !current.trim().is_empty() {
        parts.push(current);
    }
    parts
}

fn leaves(tree: &str) -> Vec<String> {
    let tree = tree.trim().trim_end_matches(';').trim();
    let Some(open) = tree.find('{') else {
        return vec![tree.to_owned()];
    };
    let prefix = tree[..open].trim().trim_end_matches(':');
    let close = matching_brace(tree, open);
    let body = &tree[open + 1..close];
    let suffix = tree[close + 1..].trim();

    let mut out = Vec::new();
    for item in split_top(body) {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let combined = if item == "self" {
            prefix.to_owned()
        } else if prefix.is_empty() {
            item.to_owned()
        } else {
            format!("{prefix}::{item}")
        };
        out.extend(leaves(&combined));
    }
    if !suffix.is_empty() {
        out = out
            .into_iter()
            .map(|leaf| format!("{leaf} {suffix}"))
            .collect();
    }
    out
}

fn is_use_start(trimmed: &str) -> bool {
    let rest = match trimmed.strip_prefix("pub(") {
        Some(rest) => match rest.find(") ") {
            Some(close) => &rest[close + 2..],
            None => return false,
        },
        None => trimmed.strip_prefix("pub ").unwrap_or(trimmed),
    };
    rest.starts_with("use ")
}

/// 去掉 `use` 行后的代码：行内出现的 `crate::…` 只可能来自表达式或类型，而不是导入。
fn code_without_uses(code: &str) -> String {
    code.lines()
        .filter(|line| !is_use_start(line.trim()))
        .collect::<Vec<_>>()
        .join("\n")
}

fn use_statements(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    for line in code.lines() {
        let trimmed = line.trim();
        if current.is_empty() {
            if !is_use_start(trimmed) {
                continue;
            }
            current.push_str(trimmed);
        } else {
            current.push(' ');
            current.push_str(trimmed);
        }
        depth += current.matches('{').count() as i32 - current.matches('}').count() as i32;
        if current.ends_with(';') && depth == 0 {
            let statement = current.trim_end_matches(';').trim();
            let statement = match statement.strip_prefix("pub(") {
                Some(rest) => rest[rest.find(") ").expect("visibility is closed") + 2..].trim(),
                None => statement.strip_prefix("pub ").unwrap_or(statement),
            };
            let statement = statement.strip_prefix("use ").unwrap_or(statement);
            out.push(statement.to_owned());
            current.clear();
        }
    }
    out
}

fn absolute(module: &[String], leaf: &str) -> Option<String> {
    let leaf = leaf.split(" as ").next().unwrap_or(leaf).trim();
    let mut segments: Vec<&str> = leaf.split("::").map(str::trim).collect();
    if segments.iter().any(|s| s.is_empty()) {
        return None;
    }
    let root = segments.remove(0);
    let mut path: Vec<String> = match root {
        "crate" => Vec::new(),
        "self" => module.to_vec(),
        "super" => {
            let mut path = module.to_vec();
            loop {
                path.pop();
                if segments.first() == Some(&"super") {
                    segments.remove(0);
                } else {
                    break;
                }
            }
            path
        }
        _ => return None,
    };
    path.extend(segments.into_iter().map(str::to_owned));
    Some(format!("crate::{}", path.join("::")))
}

fn forbidden(path: &str) -> (&'static [&'static str], &'static [&'static str]) {
    const UI_CRATES: &[&str] = &[
        "axum",
        "axum_extra",
        "tower",
        "tower_http",
        "hyper",
        "connectrpc",
        "buffa",
        "clap",
        "rust_embed",
        "wtransport",
    ];
    if path.starts_with("src/domain/") {
        (
            &[
                "crate::api",
                "crate::app",
                "crate::infra",
                "crate::jobs",
                "crate::config",
            ],
            UI_CRATES,
        )
    } else if path.starts_with("src/app/") && !path.ends_with("app/context.rs") {
        (&["crate::infra::storage"], &[])
    } else if path.starts_with("src/infra/") {
        (&["crate::api", "crate::app", "crate::jobs"], &[])
    } else {
        (&[], &[])
    }
}

/// `path` 作为完整标识符前缀出现在 `code` 里；`crate::app` 不应命中 `crate::app_models`。
fn mentions(code: &str, path: &str) -> bool {
    let mut from = 0;
    while let Some(offset) = code[from..].find(path) {
        let at = from + offset;
        let next = code[at + path.len()..].chars().next();
        if !next.is_some_and(|ch| ch.is_alphanumeric() || ch == '_') {
            return true;
        }
        from = at + path.len();
    }
    false
}

fn violations(path: &str, source: &str) -> Vec<String> {
    let code = code_only(source);
    let module = module_of(path);
    let (zones, crates) = forbidden(path);
    let mut found = Vec::new();

    for statement in use_statements(&code) {
        for leaf in leaves(&statement) {
            if leaf.starts_with('*') {
                continue;
            }
            let Some(resolved) = absolute(&module, &leaf) else {
                continue;
            };
            for zone in zones {
                if resolved == *zone || resolved.starts_with(&format!("{zone}::")) {
                    found.push(format!("{path}: `{resolved}` reaches `{zone}`"));
                }
            }
        }
    }

    let inline = code_without_uses(&code);
    for zone in zones {
        if mentions(&inline, zone) {
            found.push(format!("{path}: uses `{zone}` inline"));
        }
    }
    for name in crates {
        if code.contains(&format!("{name}::")) {
            found.push(format!("{path}: uses `{name}`"));
        }
    }
    found
}

#[test]
fn zones_respect_the_declared_direction() {
    let mut failures = Vec::new();
    for dir in ["src/domain", "src/app", "src/api", "src/jobs", "src/infra"] {
        for (path, source) in rust_sources(dir) {
            failures.extend(violations(&path, &source));
        }
    }
    assert!(
        failures.is_empty(),
        "zone boundary violated:\n{}",
        failures.join("\n")
    );
}

#[test]
fn the_guard_catches_every_import_shape() {
    let grouped = "use crate::{api::http::routes::user, domain::user::User};\n";
    assert!(
        !violations("src/domain/user/filter.rs", grouped).is_empty(),
        "a grouped import must be caught"
    );

    let relative = "use super::super::super::infra::storage::MediaStore;\n";
    assert!(
        !violations("src/domain/user/filter.rs", relative).is_empty(),
        "a super-chain import must be caught"
    );

    let inline = "fn f() -> axum::http::HeaderMap { unimplemented!() }\n";
    assert!(
        !violations("src/domain/user/filter.rs", inline).is_empty(),
        "a fully-qualified path must be caught"
    );

    let inline_zone = "fn f() { crate::infra::storage::MediaStore::new(cfg); }\n";
    assert!(
        !violations("src/domain/user/filter.rs", inline_zone).is_empty(),
        "an inline crate path must be caught"
    );

    let pub_crate = "pub(crate) use crate::app::context::Services;\n";
    assert!(
        !violations("src/domain/user/filter.rs", pub_crate).is_empty(),
        "a visibility-qualified use must be caught"
    );

    let clean = "use crate::domain::file::File;\n";
    assert!(violations("src/domain/user/filter.rs", clean).is_empty());

    let macro_like = "fn f() { crate::app_models!(); }\n";
    assert!(
        violations("src/domain/user/filter.rs", macro_like).is_empty(),
        "a longer identifier must not match a zone prefix"
    );
}
