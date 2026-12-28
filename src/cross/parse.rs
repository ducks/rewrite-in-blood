use super::*;
use tree_sitter::{Node, Parser};

fn text<'a>(n: Node, src: &'a str) -> &'a str {
    &src[n.byte_range()]
}
fn field<'a>(n: Node, key: &str, src: &'a str) -> &'a str {
    n.child_by_field_name(key)
        .map(|x| text(x, src))
        .unwrap_or("")
}
fn children(n: Node) -> Vec<Node> {
    n.named_children(&mut n.walk()).collect()
}
fn clean(t: &str) -> String {
    t.chars().filter(|c| !c.is_whitespace()).take(256).collect()
}
fn module(path: &str) -> String {
    if path.ends_with(".go") {
        return path
            .rsplit_once('/')
            .map_or(String::new(), |(a, _)| a.replace('/', "::"));
    }
    if path.ends_with(".py") {
        return path
            .trim_end_matches(".py")
            .trim_end_matches("/__init__")
            .replace('/', "::");
    }

    let base = path.trim_end_matches(".rs");
    let mut parts = base.split('/').collect::<Vec<_>>();
    if matches!(parts.last(), Some(&"lib" | &"main" | &"mod")) {
        parts.pop();
    }
    parts.retain(|p| *p != "src");
    parts.join("::")
}
fn qualify(module: &str, name: &str) -> String {
    if module.is_empty() {
        name.into()
    } else {
        format!("{module}::{name}")
    }
}
fn bind(map: &mut Map<String, String>, name: &str, path: String) {
    if map.insert(name.into(), path).is_some() {
        map.insert(name.into(), "?".into());
    }
}
fn rust_use(n: Node, src: &str, prefix: &str, map: &mut Map<String, String>) {
    if prefix.len() > 512 {
        return;
    }
    match n.kind() {
        "scoped_use_list" => {
            if let Some(list) = n.child_by_field_name("list") {
                rust_use(list, src, &qualify(prefix, field(n, "path", src)), map)
            }
        }
        "use_list" => {
            for child in children(n) {
                rust_use(child, src, prefix, map)
            }
        }
        "use_as_clause" => bind(
            map,
            field(n, "alias", src),
            qualify(prefix, field(n, "path", src)),
        ),
        _ => {
            let p = text(n, src);
            bind(map, p.rsplit("::").next().unwrap_or(p), qualify(prefix, p))
        }
    }
}
fn imports(n: Node, src: &str, map: &mut Map<String, String>) {
    match n.kind() {
        "import_spec" => {
            let path = field(n, "path", src).trim_matches(['"', '`']);
            let name = field(n, "name", src);
            bind(
                map,
                if name.is_empty() {
                    path.rsplit('/').next().unwrap_or(path)
                } else {
                    name
                },
                path.into(),
            )
        }
        "import_statement" | "import_from_statement" => {
            let module = field(n, "module_name", src);
            for child in n.children_by_field_name("name", &mut n.walk()) {
                let alias = field(child, "alias", src);
                let path = if alias.is_empty() {
                    text(child, src)
                } else {
                    field(child, "name", src)
                };
                let local = if alias.is_empty() {
                    path.split('.').next().unwrap_or(path)
                } else {
                    alias
                };
                let original = if module.is_empty() && alias.is_empty() {
                    local
                } else {
                    path
                };
                bind(
                    map,
                    local,
                    qualify(&module.replace('.', "::"), &original.replace('.', "::")),
                )
            }
        }
        _ => {}
    }
}
fn function_header(kind: &str) -> bool {
    matches!(
        kind,
        "function_item" | "function_definition" | "method_declaration" | "function_declaration"
    )
}
struct Unit<'a> {
    m: &'a mut Model,
    src: &'a str,
    path: &'a str,
    lang: &'a str,
    count: &'a mut usize,
}
impl Unit<'_> {
    fn visit(&mut self, n: Node, module: &str, depth: usize) {
        if depth > 128
            || self.m.symbols.len() >= 3000
            || *self.count >= self.m.objective().max_edges
        {
            self.m.gap(self.path, "syntax or graph limit");
            return;
        }
        let src = self.src;
        let name = field(n, "name", src);
        let kind = n.kind();
        match kind {
            "import_statement" | "import_from_statement" | "import_spec" => {
                if self.lang == "python" && n.parent().is_some_and(|p| p.kind() != "module") {
                    self.m.gap(self.path, "nested import scope");
                    return;
                }
                imports(n, src, self.m.imports.entry(self.path.into()).or_default());
                if text(n, src).contains('*') {
                    self.m.gap(self.path, "wildcard import")
                }
                return;
            }
            "class_definition" => {
                if let Some(body) = n.child_by_field_name("body") {
                    self.visit(body, &qualify(module, name), depth + 1)
                }
            }
            "function_definition" | "function_declaration" | "method_declaration" | "type_spec" => {
            }
            "if_statement" | "try_statement" | "for_statement" | "expression_statement"
                if self.lang == "python" =>
            {
                self.m.gap(self.path, "module initialization");
                return;
            }
            "decorated_definition" => {
                self.m.gap(self.path, "decorator dispatch");
                for c in children(n) {
                    self.visit(c, module, depth + 1)
                }
                return;
            }

            "use_declaration" => {
                if n.parent().is_some_and(|p| p.kind() != "source_file") {
                    self.m.gap(self.path, "nested import scope");
                    return;
                }
                if let Some(a) = n.child_by_field_name("argument") {
                    rust_use(
                        a,
                        src,
                        "",
                        self.m.imports.entry(self.path.into()).or_default(),
                    );
                }
                if text(n, src).starts_with("pub") || text(n, src).contains('*') {
                    self.m.gap(self.path, "re-export or glob requires review")
                }
                return;
            }
            "impl_item" | "mod_item" => {
                if n.child_by_field_name("trait").is_some() {
                    self.m.gap(self.path, "trait implementation dispatch")
                }
                let part = if kind == "impl_item" {
                    field(n, "type", src)
                } else {
                    name
                };
                if let Some(body) = n.child_by_field_name("body") {
                    self.visit(body, &qualify(module, part), depth + 1)
                }
                return;
            }
            "macro_invocation" => {
                self.m.gap(self.path, "unexpanded item macro");
                return;
            }
            "function_item" | "struct_item" | "enum_item" | "type_item" | "trait_item" => (),
            _ => {
                for child in children(n) {
                    self.visit(child, module, depth + 1)
                }
                return;
            }
        }
        if name.is_empty() {
            return;
        }
        let receiver = field(n, "receiver", src)
            .trim_matches(['(', ')'])
            .split_whitespace()
            .last()
            .unwrap_or("")
            .trim_start_matches('*');
        let namespace = qualify(module, receiver);
        let module = if receiver.is_empty() {
            module
        } else {
            &namespace
        };
        let id = qualify(module, name);
        if id.len() > 512 {
            self.m.gap(self.path, "identifier length limit");
            return;
        }
        let body = n.child_by_field_name("body");
        let header = &src[n.start_byte()..body.map_or(n.end_byte(), |b| b.start_byte())];
        let signature = if !function_header(kind) || header.contains(['=', '"']) {
            format!("{kind} {name} (details withheld)")
        } else {
            header
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(512)
                .collect()
        };
        let mut flags = String::new();
        let mut prev = n.prev_named_sibling();
        while let Some(attr) = prev.filter(|v| v.kind() == "attribute_item") {
            flags.push_str(text(attr, src));
            prev = attr.prev_named_sibling();
        }
        let test = flags.contains("test")
            || name.starts_with("test_")
            || self.path.ends_with("_test.go")
            || self
                .path
                .rsplit('/')
                .next()
                .unwrap_or("")
                .starts_with("test_");
        let function = function_header(kind);
        let public = match self.lang {
            "python" => !name.starts_with('_'),
            "go" => name.starts_with(char::is_uppercase),
            _ => header.starts_with("pub "),
        };
        if name == "init" && self.lang == "go" {
            self.m.gap(self.path, "package init")
        }

        let mut symbol = Symbol {
            path: self.path.into(),
            module: module.into(),
            lang: self.lang.into(),
            line: n.start_position().row + 1,
            end: n.end_position().row + 1,
            kind: if function { "function" } else { "type" }.into(),
            public,
            test,
            signature,
            ..Default::default()
        };
        let mut shadow = Set::new();
        if let Some(params) = n.child_by_field_name("parameters") {
            for p in children(params) {
                if p.kind() == "identifier" {
                    shadow.insert(clean(text(p, src)));
                } else if let Some(param) =
                    p.child_by_field_name("name").or_else(|| p.named_child(0))
                {
                    shadow.insert(clean(text(param, src)));
                }
            }
        }
        let mut stack = vec![n];
        let mut h = Sha256::new();
        while let Some(x) = stack.pop() {
            if x != n && function_header(x.kind()) {
                self.m.gap(self.path, "nested function scope unresolved");
                shadow.insert(field(x, "name", src).into());
                continue;
            }
            if (kind == "class_definition" && x.kind() == "block") || x.kind().contains("comment") {
                continue;
            }
            if x.child_count() == 0 {
                h.update(text(x, src));
                h.update([0]);
            } else {
                stack.extend(
                    x.children(&mut x.walk())
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev(),
                );
            }
            let mut edge = |kind: &str, value: &str, uncertain: bool| {
                if *self.count >= self.m.objective().max_edges {
                    return;
                }
                *self.count += 1;
                symbol.refs.push(Edge {
                    line: x.start_position().row + 1,
                    name: clean(value),
                    kind: kind.into(),
                    certainty: if uncertain { "unresolved" } else { "pending" }.into(),
                    target: String::new(),
                    reason: if uncertain {
                        "dynamic, conditional, macro or shadowed"
                    } else {
                        ""
                    }
                    .into(),
                    effect: None,
                });
            };
            match x.kind() {
                "parameter" | "let_declaration" => {
                    shadow.insert(clean(field(x, "pattern", src)));
                }
                "assignment" | "short_var_declaration" | "assignment_statement" => {
                    let left = clean(field(x, "left", src));
                    shadow.insert(left.clone());
                    if left.contains('.') || left.contains('[') {
                        edge("mutation", "state mutation", true)
                    }
                }
                "global_statement" | "nonlocal_statement" => {
                    edge("mutation", "global mutation", true)
                }
                "go_statement" => edge("concurrency", "goroutine", true),
                "call_expression" | "call" => {
                    let call = field(x, "function", src);
                    let head = call.split(['.', ':']).next().unwrap_or("");
                    let dynamic = shadow.contains(head)
                        || call.contains('(')
                        || (call.contains('.')
                            && (self.lang == "rust"
                                || !self
                                    .m
                                    .imports
                                    .get(self.path)
                                    .is_some_and(|v| v.contains_key(head))));
                    let label = if call.contains(['"', '\'', '(', '[']) {
                        "<dynamic>".into()
                    } else {
                        call.replace('.', "::")
                    };
                    edge("call", &label, dynamic);
                }
                "use_declaration" | "import_statement" | "import_from_statement" => {
                    edge("import", "local import", true)
                }
                "macro_invocation" => edge("macro", field(x, "macro", src), true),
                "type_identifier"
                    if x.parent()
                        .is_some_and(|p| p.kind() != "scoped_type_identifier") =>
                {
                    edge("type", text(x, src), false)
                }
                "scoped_type_identifier" => edge("type", text(x, src), false),
                "unsafe_block" => edge("unsafe", "unsafe", true),
                _ => {}
            }
        }
        if flags.contains("cfg") && !test {
            self.m.gap(self.path, "cfg alternatives unresolved");
            symbol.refs.push(Edge {
                line: symbol.line,
                name: "cfg".into(),
                kind: "configuration".into(),
                certainty: "unresolved".into(),
                reason: "conditional build".into(),
                target: String::new(),
                effect: None,
            });
        }
        symbol.body = format!("{:x}", h.finalize());
        if let Some(other) = self.m.symbols.get_mut(&id) {
            other.kind = "ambiguous".into();
            self.m
                .gap(self.path, &format!("ambiguous declaration {id}"));
        } else {
            self.m.symbols.insert(id, symbol);
        }
    }
}
pub(super) fn file(
    m: &mut Model,
    path: &str,
    lang: &str,
    src: &str,
    count: &mut usize,
) -> Result<()> {
    let mut parser = Parser::new();
    let grammar = match lang {
        "go" => tree_sitter_go::LANGUAGE,
        "python" => tree_sitter_python::LANGUAGE,
        _ => tree_sitter_rust::LANGUAGE,
    };
    parser.set_language(&grammar.into())?;
    if lang == "go"
        && src
            .lines()
            .any(|s| s.starts_with("//go:build") || s.starts_with("// +build"))
    {
        m.gap(path, "conditional build tags")
    }

    let tree = parser.parse(src, None).context("parse failed")?;
    let mut stack = vec![(tree.root_node(), 0)];
    while let Some((n, depth)) = stack.pop() {
        if depth > 128 {
            m.gap(path, "syntax depth limit");
            return Ok(());
        }
        stack.extend(children(n).into_iter().map(|c| (c, depth + 1)));
    }
    if tree.root_node().has_error() {
        m.gap(path, "malformed syntax");
        return Ok(());
    }
    if path.ends_with("build.rs") {
        m.gap(path, "build script not executed")
    }
    Unit {
        m,
        src,
        path,
        lang,
        count,
    }
    .visit(tree.root_node(), &module(path), 0);
    Ok(())
}
