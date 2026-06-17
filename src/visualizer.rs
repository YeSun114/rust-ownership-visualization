//! Visualizer: render OwnershipGraph as Mermaid, ASCII, or colored terminal output.

use crate::{OwnershipEdge, OwnershipGraph, Variable};
use colored::*;
use std::collections::{BTreeSet, HashMap, HashSet};

pub enum OutputFormat {
    Mermaid,
    Ascii,
    Colored,
}

pub fn render(graph: &OwnershipGraph, format: OutputFormat) -> String {
    match format {
        OutputFormat::Mermaid => render_mermaid(graph),
        OutputFormat::Ascii => render_ascii(graph),
        OutputFormat::Colored => render_colored(graph),
    }
}

fn render_mermaid(graph: &OwnershipGraph) -> String {
    let mut o = String::new();
    o.push_str("`mermaid\ngraph TD\n");
    o.push_str(&format!(
        "    title[\"{} - Ownership\"]\n\n",
        graph.file_path
    ));

    let groups = group_by_scope(graph);
    for (sid, (s, e)) in &groups {
        if *sid == 0 {
            continue;
        }
        let vs: Vec<_> = graph
            .variables
            .iter()
            .filter(|v| v.scope_id == *sid)
            .collect();
        if vs.is_empty() {
            continue;
        }
        o.push_str(&format!(
            "    subgraph scope{}[\"scope L{}-L{}\"]\n",
            sid, s, e
        ));
        for v in &vs {
            let icon = if v.is_copy {
                "C"
            } else if v.is_reference {
                "R"
            } else {
                "O"
            };
            let ty = v.var_type.as_deref().unwrap_or("?");
            o.push_str(&format!(
                "        {n}[\"{icon} {n}: {ty}\"]\n",
                n = v.name,
                icon = icon,
                ty = ty
            ));
        }
        o.push_str("    end\n\n");
    }

    for edge in &graph.edges {
        match edge {
            OwnershipEdge::Move { from, to, line } => {
                o.push_str(&format!("    {from} -->|\"move L{line}\"| {to}\n"))
            }
            OwnershipEdge::ImmutableBorrow { from, to, line } => {
                o.push_str(&format!("    {from} -.->|\"&L{line}\"| {to}\n"))
            }
            OwnershipEdge::MutableBorrow { from, to, line } => {
                o.push_str(&format!("    {from} ==>|\"&mut L{line}\"| {to}\n"))
            }
            OwnershipEdge::Drop { var, line } => {
                o.push_str(&format!("    {var} --> DROP_{var}[\"drop L{line}\"]\n"))
            }
            OwnershipEdge::FunctionCall {
                func_name,
                arg_vars,
                line,
                ..
            } => {
                let label = format!("{}({}) L{}", func_name, arg_vars.join(", "), line);
                for a in arg_vars {
                    o.push_str(&format!("    {a} -->|\"{label}\"| R{line}[\"call\"]\n"));
                }
            }
        }
    }
    o.push_str("`\n");
    o
}

fn render_ascii(graph: &OwnershipGraph) -> String {
    let mut o = String::new();
    o.push_str("+==============================================+\n");
    o.push_str(&format!("| Ownership: {:34} |\n", graph.file_path));
    o.push_str("+==============================================+\n\n");

    let mut children: HashMap<&str, Vec<&OwnershipEdge>> = HashMap::new();
    for edge in &graph.edges {
        let from = match edge {
            OwnershipEdge::Move { from, .. }
            | OwnershipEdge::ImmutableBorrow { from, .. }
            | OwnershipEdge::MutableBorrow { from, .. } => from.as_str(),
            OwnershipEdge::FunctionCall { arg_vars, .. } => {
                for a in arg_vars {
                    children.entry(a.as_str()).or_default().push(edge);
                }
                continue;
            }
            OwnershipEdge::Drop { .. } => continue,
        };
        children.entry(from).or_default().push(edge);
    }

    // Exclude all edge targets (move + borrow) from roots
    let targets: HashSet<&str> = graph
        .edges
        .iter()
        .filter_map(|e| match e {
            OwnershipEdge::Move { to, .. }
            | OwnershipEdge::ImmutableBorrow { to, .. }
            | OwnershipEdge::MutableBorrow { to, .. } => Some(to.as_str()),
            _ => None,
        })
        .collect();

    let roots: BTreeSet<&str> = graph
        .variables
        .iter()
        .map(|v| v.name.as_str())
        .filter(|n| !targets.contains(n))
        .collect();

    for rn in &roots {
        if let Some(v) = graph.variables.iter().find(|v| v.name == *rn) {
            print_tree(graph, &children, v, "", true, &mut o);
        }
    }

    o.push_str("\n--- Events ---\n");
    for edge in &graph.edges {
        match edge {
            OwnershipEdge::Move { from, to, line } => {
                o.push_str(&format!("  L{:>3}: {} --move--> {}\n", line, from, to))
            }
            OwnershipEdge::ImmutableBorrow { from, to, line } => {
                o.push_str(&format!("  L{:>3}: {} --&--> {}\n", line, from, to))
            }
            OwnershipEdge::MutableBorrow { from, to, line } => {
                o.push_str(&format!("  L{:>3}: {} --&mut--> {}\n", line, from, to))
            }
            OwnershipEdge::Drop { var, line } => {
                o.push_str(&format!("  L{:>3}: {} drop\n", line, var))
            }
            OwnershipEdge::FunctionCall {
                func_name,
                arg_vars,
                line,
                ..
            } => o.push_str(&format!(
                "  L{:>3}: {}({})\n",
                line,
                func_name,
                arg_vars.join(", ")
            )),
        }
    }
    o
}

fn print_tree(
    graph: &OwnershipGraph,
    children: &HashMap<&str, Vec<&OwnershipEdge>>,
    var: &Variable,
    prefix: &str,
    is_last: bool,
    output: &mut String,
) {
    let connector = "+-- ";
    let ty = var.var_type.as_deref().unwrap_or("?");
    output.push_str(&format!("{}{}{} ", prefix, connector, var.name));
    if var.is_copy {
        output.push_str(&format!("(Copy: {})\n", ty));
    } else if var.is_reference {
        let t = var.ref_target.as_deref().unwrap_or("?");
        output.push_str(&format!("(&{}: {})\n", t, ty));
    } else {
        output.push_str(&format!("({})\n", ty));
    }

    if let Some(edges) = children.get(var.name.as_str()) {
        let ext = if is_last { "    " } else { "|   " };
        for (i, edge) in edges.iter().enumerate() {
            let last = i == edges.len() - 1;
            let np = format!("{}{}", prefix, ext);
            let pipe = if last { "    " } else { "|   " };
            match edge {
                OwnershipEdge::Move { to, line, .. } => {
                    if let Some(cv) = graph.variables.iter().find(|v| v.name == *to) {
                        output.push_str(&format!("{}+-- L{}: move -->\n", np, line));
                        let cp = format!("{}{}", np, pipe);
                        print_tree(graph, children, cv, &cp, last, output);
                    }
                }
                OwnershipEdge::ImmutableBorrow { to, line, .. } => {
                    let vt = graph
                        .variables
                        .iter()
                        .find(|v| v.name == *to)
                        .and_then(|v| v.var_type.clone())
                        .unwrap_or_else(|| "?".to_string());
                    output.push_str(&format!("{}+-- L{}: &{} ({})\n", np, line, to, vt));
                }
                OwnershipEdge::MutableBorrow { to, line, .. } => {
                    let vt = graph
                        .variables
                        .iter()
                        .find(|v| v.name == *to)
                        .and_then(|v| v.var_type.clone())
                        .unwrap_or_else(|| "?".to_string());
                    output.push_str(&format!("{}+-- L{}: &mut {} ({})\n", np, line, to, vt));
                }
                _ => {}
            }
        }
    }
}

fn render_colored(graph: &OwnershipGraph) -> String {
    let mut o = String::new();
    o.push_str(&format!(
        "{} {}\n",
        "Ownership Analysis".bold().underline(),
        graph.file_path.cyan()
    ));
    o.push_str(&"-".repeat(60).dimmed().to_string());
    o.push('\n');
    o.push_str(&format!(
        "\n{} total: {}\n\n",
        "Variables".bold(),
        graph.variables.len()
    ));
    for var in &graph.variables {
        let si = graph
            .scopes
            .iter()
            .find(|(id, _, _)| *id == var.scope_id)
            .map(|(_, s, e)| format!("L{}-L{}", s, e))
            .unwrap_or_else(|| "global".to_string());
        let ts = var.var_type.as_deref().unwrap_or("?");
        let icon = if var.is_copy {
            "[C]".green()
        } else if var.is_reference {
            "[&]".blue()
        } else {
            "[O]".yellow()
        };
        o.push_str(&format!(
            "  {} {} [{}] L{} | {}\n",
            icon,
            var.name.bold(),
            ts.cyan(),
            var.defined_at.to_string().magenta(),
            si.dimmed()
        ));
    }
    o.push_str(&format!(
        "\n{} total: {}\n\n",
        "Events".bold(),
        graph.edges.len()
    ));
    for edge in &graph.edges {
        match edge {
            OwnershipEdge::Move { from, to, line } => o.push_str(&format!(
                "  M L{:<4} {} {} {}\n",
                line.to_string().dimmed(),
                from.red(),
                "--move-->".red().bold(),
                to.red()
            )),
            OwnershipEdge::ImmutableBorrow { from, to, line } => o.push_str(&format!(
                "  B L{:<4} {} {} {}\n",
                line.to_string().dimmed(),
                from.blue(),
                "--&-->".blue().bold(),
                to.blue()
            )),
            OwnershipEdge::MutableBorrow { from, to, line } => o.push_str(&format!(
                "  BM L{:<4} {} {} {}\n",
                line.to_string().dimmed(),
                from.purple(),
                "--&mut-->".purple().bold(),
                to.purple()
            )),
            OwnershipEdge::Drop { var, line } => o.push_str(&format!(
                "  D L{:<4} {} dropped\n",
                line.to_string().dimmed(),
                var.dimmed()
            )),
            OwnershipEdge::FunctionCall {
                func_name,
                arg_vars,
                line,
                ..
            } => o.push_str(&format!(
                "  F L{:<4} {}({})\n",
                line.to_string().dimmed(),
                func_name.green(),
                arg_vars.join(", ").green()
            )),
        }
    }
    o.push_str(&format!("\n{}", "-".repeat(60).dimmed()));
    o.push('\n');
    o
}

fn group_by_scope(graph: &OwnershipGraph) -> HashMap<usize, (usize, usize)> {
    let mut g = HashMap::new();
    for v in &graph.variables {
        if v.scope_id == 0 {
            continue;
        }
        let e = g.entry(v.scope_id).or_insert_with(|| {
            graph
                .scopes
                .iter()
                .find(|(id, _, _)| *id == v.scope_id)
                .map(|(_, s, e)| (*s, *e))
                .unwrap_or((v.defined_at, v.last_used_at))
        });
        e.0 = e.0.min(v.defined_at);
        e.1 = e.1.max(v.last_used_at);
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyzer::analyze;
    use crate::parser::parse_str;

    #[test]
    fn test_render_mermaid() {
        let code = r#"fn main() { let s1 = String::from("hello"); let s2 = s1; }"#;
        let file = parse_str(code).unwrap();
        let graph = analyze(&file, "test.rs", code);
        let out = render_mermaid(&graph);
        assert!(out.contains("graph TD"));
        assert!(out.contains("s1"));
        assert!(out.contains("s2"));
    }

    #[test]
    fn test_render_colored() {
        let code = r#"fn main() { let x = 42; let y = &x; }"#;
        let file = parse_str(code).unwrap();
        let graph = analyze(&file, "test.rs", code);
        let out = render_colored(&graph);
        assert!(out.contains("x"));
        assert!(out.contains("y"));
    }
}

pub fn render_html(mermaid_text: &str, title: &str) -> String {
    let content = mermaid_text
        .strip_prefix("`mermaid\n")
        .and_then(|s| s.strip_suffix("\n"))
        .unwrap_or(mermaid_text);

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>{title}</title>
    <script src="https://cdn.jsdelivr.net/npm/mermaid@10/dist/mermaid.min.js"></script>
    <script>
        mermaid.initialize({{ startOnLoad: true, theme: 'default' }});
    </script>
    <style>
        body {{
            font-family: system-ui, -apple-system, sans-serif;
            max-width: 1200px;
            margin: 2rem auto;
            padding: 0 1rem;
            background: #fafafa;
            color: #333;
        }}
        h1 {{
            text-align: center;
            color: #2c3e50;
            border-bottom: 2px solid #3498db;
            padding-bottom: 0.5rem;
        }}
        pre.mermaid {{
            background: #fff;
            border: 1px solid #e0e0e0;
            border-radius: 8px;
            padding: 1.5rem;
            box-shadow: 0 2px 8px rgba(0,0,0,0.06);
        }}
    </style>
</head>
<body>
    <h1>{title}</h1>
    <pre class="mermaid">
{content}
    </pre>
</body>
</html>"#
    )
}
