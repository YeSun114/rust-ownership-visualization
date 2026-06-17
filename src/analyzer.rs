use crate::{is_copy_type, OwnershipEdge, OwnershipGraph, Variable};
use proc_macro2::Span;
use std::collections::HashMap;
use syn::spanned::Spanned;

#[derive(Debug, Clone, Default)]
struct Scope {
    id: usize,
    start_line: usize,
    vars: HashMap<String, ScopeVar>,
}

#[derive(Debug, Clone)]
struct ScopeVar {
    name: String,
    is_copy: bool,
    last_used_at: usize,
    var_type: Option<String>,
}

fn span_line(span: Span) -> usize {
    span.start().line
}
fn span_end_line(span: Span) -> usize {
    span.end().line
}

fn type_string(ty: &syn::Type) -> String {
    quote::quote!(#ty).to_string().replace(' ', "")
}

fn extract_reference(expr: &syn::Expr) -> Option<(String, bool)> {
    if let syn::Expr::Reference(expr_ref) = expr {
        if let syn::Expr::Path(expr_path) = &*expr_ref.expr {
            let n = expr_path
                .path
                .segments
                .last()
                .map(|s| s.ident.to_string())
                .unwrap_or_default();
            return Some((n, expr_ref.mutability.is_some()));
        }
    }
    None
}

fn extract_var_name(expr: &syn::Expr) -> Option<String> {
    match expr {
        syn::Expr::Path(ep) => ep
            .path
            .segments
            .last()
            .map(|s| s.ident.to_string())
            .filter(|n| !n.chars().next().is_some_and(|c| c.is_uppercase())),
        _ => None,
    }
}

fn try_infer_type_from_init(init: &syn::Expr) -> Option<String> {
    match init {
        syn::Expr::Call(ec) => {
            if let syn::Expr::Path(ep) = &*ec.func {
                let ps = ep
                    .path
                    .segments
                    .iter()
                    .map(|s| s.ident.to_string())
                    .collect::<Vec<_>>()
                    .join("::");
                match ps.as_str() {
                    "String::from" | "String::new" => Some("String".into()),
                    "Vec::new" => Some("Vec".into()),
                    "Box::new" => Some("Box".into()),
                    "HashMap::new" => Some("HashMap".into()),
                    "HashSet::new" => Some("HashSet".into()),
                    _ => None,
                }
            } else {
                None
            }
        }
        syn::Expr::Macro(em) => {
            let mn = em
                .mac
                .path
                .segments
                .last()
                .map(|s| s.ident.to_string())
                .unwrap_or_default();
            match mn.as_str() {
                "vec" => Some("Vec".into()),
                "format" => Some("String".into()),
                _ => None,
            }
        }
        _ => None,
    }
}

fn extract_pat_info(pat: &syn::Pat) -> Option<(String, Option<&syn::Type>)> {
    match pat {
        syn::Pat::Ident(pi) => Some((pi.ident.to_string(), None)),
        syn::Pat::Type(pt) => {
            if let syn::Pat::Ident(pi) = &*pt.pat {
                Some((pi.ident.to_string(), Some(pt.ty.as_ref())))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn extract_pat_name(pat: &syn::Pat) -> Option<String> {
    match pat {
        syn::Pat::Ident(pi) => Some(pi.ident.to_string()),
        syn::Pat::Type(pt) => {
            if let syn::Pat::Ident(pi) = &*pt.pat {
                Some(pi.ident.to_string())
            } else {
                None
            }
        }
        _ => None,
    }
}

struct Analyzer {
    graph: OwnershipGraph,
    scopes: Vec<Scope>,
    next_scope_id: usize,
    fn_return_types: HashMap<String, String>,
}

impl Analyzer {
    fn new(graph: OwnershipGraph, fn_return_types: HashMap<String, String>) -> Self {
        Self {
            graph,
            scopes: vec![Scope {
                id: 0,
                start_line: 0,
                vars: HashMap::new(),
            }],
            next_scope_id: 1,
            fn_return_types,
        }
    }

    fn current_scope(&self) -> &Scope {
        self.scopes.last().unwrap()
    }
    fn current_scope_mut(&mut self) -> &mut Scope {
        self.scopes.last_mut().unwrap()
    }

    fn push_scope(&mut self, start_line: usize) {
        let id = self.next_scope_id;
        self.next_scope_id += 1;
        self.scopes.push(Scope {
            id,
            start_line,
            vars: HashMap::new(),
        });
    }

    fn pop_scope(&mut self, end_line: usize) {
        if let Some(scope) = self.scopes.pop() {
            self.graph
                .scopes
                .push((scope.id, scope.start_line, end_line));
            for var in scope.vars.values() {
                self.graph.edges.push(OwnershipEdge::Drop {
                    var: var.name.clone(),
                    line: end_line,
                });
            }
        }
    }

    fn is_literal(expr: &syn::Expr) -> bool {
        matches!(expr, syn::Expr::Lit(_) | syn::Expr::Unary(_))
    }

    fn add_variable(&mut self, name: &str, ty: Option<&syn::Type>, line: usize, scope_id: usize) {
        let var_type = ty.map(type_string);
        let is_copy = ty
            .is_some_and(|t| is_copy_type(&type_string(t)) || matches!(t, syn::Type::Reference(_)));
        let is_reference = ty
            .map(|t| matches!(t, syn::Type::Reference(_)))
            .unwrap_or(false);
        self.current_scope_mut().vars.insert(
            name.to_string(),
            ScopeVar {
                name: name.to_string(),
                is_copy,
                last_used_at: line,
                var_type: var_type.clone(),
            },
        );
        self.graph.variables.push(Variable {
            name: name.to_string(),
            var_type,
            defined_at: line,
            scope_id,
            is_copy,
            is_reference,
            ref_target: None,
            last_used_at: line,
        });
    }

    fn set_var_type(&mut self, name: &str, type_name: &str, is_cp: bool) {
        if let Some(v) = self
            .graph
            .variables
            .iter_mut()
            .rev()
            .find(|v| v.name == name)
        {
            v.var_type = Some(type_name.to_string());
            v.is_copy = is_cp;
        }
        if let Some(sv) = self.current_scope_mut().vars.get_mut(name) {
            sv.var_type = Some(type_name.to_string());
            sv.is_copy = is_cp;
        }
    }

    fn set_var_copy(&mut self, name: &str, is_cp: bool) {
        if let Some(v) = self
            .graph
            .variables
            .iter_mut()
            .rev()
            .find(|v| v.name == name)
        {
            v.is_copy = is_cp;
        }
        if let Some(sv) = self.current_scope_mut().vars.get_mut(name) {
            sv.is_copy = is_cp;
        }
    }

    fn lookup_var_info(&self, name: &str) -> (bool, Option<String>) {
        for scope in self.scopes.iter().rev() {
            if let Some(sv) = scope.vars.get(name) {
                return (sv.is_copy, sv.var_type.clone());
            }
        }
        (false, None)
    }

    fn analyze_let_init(&mut self, init_expr: &syn::Expr, bound_name: &str, line: usize) {
        // &x and &mut x
        if let Some((ref_name, is_mut_ref)) = extract_reference(init_expr) {
            if let Some(var) = self
                .graph
                .variables
                .iter_mut()
                .rev()
                .find(|v| v.name == *bound_name)
            {
                var.ref_target = Some(ref_name.clone());
                var.is_reference = true;
            }
            let (_, target_ty_opt) = self.lookup_var_info(&ref_name);
            if let Some(target_ty) = target_ty_opt {
                let ref_ty = if is_mut_ref {
                    format!("&mut {}", target_ty)
                } else {
                    format!("&{}", target_ty)
                };
                let is_cp = is_copy_type(&ref_ty);
                self.set_var_type(bound_name, &ref_ty, is_cp);
            }
            let edge = if is_mut_ref {
                OwnershipEdge::MutableBorrow {
                    from: ref_name,
                    to: bound_name.to_string(),
                    line,
                }
            } else {
                OwnershipEdge::ImmutableBorrow {
                    from: ref_name,
                    to: bound_name.to_string(),
                    line,
                }
            };
            self.graph.edges.push(edge);
            return;
        }

        // let y = x;
        if let Some(ref var_name) = extract_var_name(init_expr) {
            let (is_source_copy, source_ty_opt) = self.lookup_var_info(var_name);
            if is_source_copy {
                self.graph.edges.push(OwnershipEdge::ImmutableBorrow {
                    from: var_name.clone(),
                    to: bound_name.to_string(),
                    line,
                });
                self.set_var_copy(bound_name, true);
            } else {
                self.graph.edges.push(OwnershipEdge::Move {
                    from: var_name.clone(),
                    to: bound_name.to_string(),
                    line,
                });
            }
            if let Some(ty) = source_ty_opt {
                let is_cp = self.lookup_var_info(var_name).0;
                self.set_var_type(bound_name, &ty, is_cp);
            }
            return;
        }

        // let y = x.method();
        if let syn::Expr::MethodCall(mc) = init_expr {
            if let Some(rn) = extract_var_name(&mc.receiver) {
                let (is_cp, ty_opt) = self.lookup_var_info(&rn);
                let method = mc.method.to_string();
                if matches!(method.as_str(), "into" | "unwrap" | "expect") {
                    self.mark_var_moved(&rn, line);
                } else {
                    self.graph.edges.push(OwnershipEdge::ImmutableBorrow {
                        from: rn,
                        to: bound_name.to_string(),
                        line,
                    });
                }
                if let Some(ty) = ty_opt {
                    self.set_var_type(bound_name, &ty, is_cp);
                }
            }
            return;
        }

        // let y = func(args);
        if let syn::Expr::Call(expr_call) = init_expr {
            let func_name = match &*expr_call.func {
                syn::Expr::Path(ep) => ep
                    .path
                    .segments
                    .last()
                    .map(|s| s.ident.to_string())
                    .unwrap_or_default(),
                _ => String::from("<closure>"),
            };
            let arg_vars: Vec<String> =
                expr_call.args.iter().filter_map(extract_var_name).collect();
            if !arg_vars.is_empty() {
                let takes_ownership = matches!(
                    func_name.as_str(),
                    "drop" | "send" | "spawn" | "insert" | "push" | "write" | "print" | "save"
                );
                if takes_ownership || func_name != "clone" {
                    for av in &arg_vars {
                        self.mark_var_moved(av, line);
                    }
                }
                self.graph.edges.push(OwnershipEdge::FunctionCall {
                    caller_var: bound_name.to_string(),
                    func_name,
                    arg_vars,
                    line,
                });
            }
        }
    }

    fn mark_var_moved(&mut self, name: &str, line: usize) {
        if let Some(var) = self
            .graph
            .variables
            .iter_mut()
            .rev()
            .find(|v| v.name == name)
        {
            var.last_used_at = line;
        }
    }

    fn touch_var(&mut self, name: &str, line: usize) {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(var) = scope.vars.get_mut(name) {
                var.last_used_at = line;
                break;
            }
        }
        if let Some(gv) = self
            .graph
            .variables
            .iter_mut()
            .rev()
            .find(|v| v.name == name)
        {
            gv.last_used_at = line;
        }
    }
}

// --- AST traversals ---

fn analyze_block(a: &mut Analyzer, block: &syn::Block) {
    for stmt in &block.stmts {
        analyze_stmt(a, stmt);
    }
}

fn analyze_stmt(a: &mut Analyzer, stmt: &syn::Stmt) {
    match stmt {
        syn::Stmt::Local(local) => {
            let line = span_line(local.span());
            let scope_id = a.current_scope().id;
            if let Some((name, var_ty)) = extract_pat_info(&local.pat) {
                a.add_variable(&name, var_ty, line, scope_id);
                if var_ty.is_none() {
                    if let Some(init) = &local.init {
                        if let Some(inferred) = try_infer_type_from_init(&init.expr) {
                            a.set_var_type(&name, &inferred, is_copy_type(&inferred));
                        }
                    }
                }
                if let Some(init) = &local.init {
                    if Analyzer::is_literal(&init.expr) {
                        a.set_var_copy(&name, true);
                    }
                }
            }
            if let Some(init) = &local.init {
                if let Some(name) = extract_pat_name(&local.pat) {
                    a.analyze_let_init(&init.expr, &name, line);
                }
            }
        }
        syn::Stmt::Expr(expr, _) => analyze_expr_for_usage(a, expr),
        syn::Stmt::Item(syn::Item::Fn(item_fn)) => analyze_fn(a, item_fn),
        _ => {}
    }
}

fn analyze_expr_for_usage(a: &mut Analyzer, expr: &syn::Expr) {
    match expr {
        syn::Expr::Path(ep) => {
            if let Some(seg) = ep.path.segments.last() {
                a.touch_var(&seg.ident.to_string(), span_line(expr.span()));
            }
        }
        syn::Expr::Call(ec) => {
            for arg in &ec.args {
                analyze_expr_for_usage(a, arg);
            }
        }
        syn::Expr::Macro(em) => {
            let line = span_line(expr.span());
            for token in em.mac.tokens.clone() {
                if let proc_macro2::TokenTree::Ident(ident) = token {
                    a.touch_var(&ident.to_string(), line);
                }
            }
        }
        syn::Expr::MethodCall(mc) => {
            analyze_expr_for_usage(a, &mc.receiver);
            for arg in &mc.args {
                analyze_expr_for_usage(a, arg);
            }
        }
        syn::Expr::Block(block) => analyze_block_with_scope(a, &block.block),
        _ => {}
    }
}

fn analyze_block_with_scope(a: &mut Analyzer, block: &syn::Block) {
    let start = span_line(block.span());
    a.push_scope(start);
    analyze_block(a, block);
    let end = span_end_line(block.span());
    a.pop_scope(end);
}

fn analyze_fn(a: &mut Analyzer, item_fn: &syn::ItemFn) {
    let line = span_line(item_fn.sig.span());
    let scope_id = a.current_scope().id;
    for param in &item_fn.sig.inputs {
        if let syn::FnArg::Typed(pt) = param {
            if let syn::Pat::Ident(pi) = &*pt.pat {
                a.add_variable(&pi.ident.to_string(), Some(pt.ty.as_ref()), line, scope_id);
            }
        }
    }
    analyze_block_with_scope(a, &item_fn.block);
}

pub fn analyze(file: &syn::File, file_path: &str, _source: &str) -> OwnershipGraph {
    let mut a = Analyzer::new(OwnershipGraph::new(file_path), fn_return_types);
    a.graph.scopes.push((0, 0, 0));
    for item in &file.items {
        match item {
            syn::Item::Fn(item_fn) => analyze_fn(&mut a, item_fn),
            syn::Item::Static(s) => {
                a.add_variable(
                    &s.ident.to_string(),
                    Some(s.ty.as_ref()),
                    span_line(s.span()),
                    0,
                );
            }
            syn::Item::Const(c) => {
                a.add_variable(
                    &c.ident.to_string(),
                    Some(c.ty.as_ref()),
                    span_line(c.span()),
                    0,
                );
            }
            _ => {}
        }
    }
    a.graph
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_str;

    #[test]
    fn test_simple_move() {
        let code = r#"fn main() { let s1 = String::from("hello"); let s2 = s1; }"#;
        let file = parse_str(code).unwrap();
        let graph = analyze(&file, "test.rs", code);
        assert!(graph
            .edges
            .iter()
            .any(|e| matches!(e, OwnershipEdge::Move { .. })));
    }

    #[test]
    fn test_immutable_borrow() {
        let code = r#"fn main() { let x = 42; let y = &x; }"#;
        let file = parse_str(code).unwrap();
        let graph = analyze(&file, "test.rs", code);
        assert!(graph
            .edges
            .iter()
            .any(|e| matches!(e, OwnershipEdge::ImmutableBorrow { .. })));
    }

    #[test]
    fn test_copy_type_no_move() {
        let code = r#"fn main() { let x = 42; let y = x; let z = x; }"#;
        let file = parse_str(code).unwrap();
        let graph = analyze(&file, "test.rs", code);
        assert!(!graph
            .edges
            .iter()
            .any(|e| matches!(e, OwnershipEdge::Move { .. })));
    }
}









