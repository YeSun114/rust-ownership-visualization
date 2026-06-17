//! Integration tests for rust-ownership-viz.
//! Tests various Rust ownership patterns end-to-end.

use rust_ownership_viz::{
    analyzer::analyze,
    parser::parse_str,
    visualizer::{self, OutputFormat},
    OwnershipEdge,
};

fn count_edges(
    graph: &rust_ownership_viz::OwnershipGraph,
    predicate: fn(&OwnershipEdge) -> bool,
) -> usize {
    graph.edges.iter().filter(|e| predicate(e)).count()
}

fn is_move(e: &OwnershipEdge) -> bool {
    matches!(e, OwnershipEdge::Move { .. })
}
fn is_borrow(e: &OwnershipEdge) -> bool {
    matches!(e, OwnershipEdge::ImmutableBorrow { .. })
}
fn is_mut_borrow(e: &OwnershipEdge) -> bool {
    matches!(e, OwnershipEdge::MutableBorrow { .. })
}
fn is_drop(e: &OwnershipEdge) -> bool {
    matches!(e, OwnershipEdge::Drop { .. })
}

// 鈹€鈹€ Basic ownership patterns 鈹€鈹€

#[test]
fn test_string_move_between_variables() {
    let code = r#"
fn main() {
    let a = String::from("hello");
    let b = a;
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    assert_eq!(count_edges(&graph, is_move), 1);
    assert!(graph.variables.iter().any(|v| v.name == "a"));
    assert!(graph.variables.iter().any(|v| v.name == "b"));
}

#[test]
fn test_vec_move() {
    let code = r#"
fn main() {
    let v1 = vec![1, 2, 3];
    let v2 = v1;
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    assert!(count_edges(&graph, is_move) >= 1);
}

// 鈹€鈹€ Copy types 鈹€鈹€

#[test]
fn test_copy_types_no_move() {
    let code = r#"
fn main() { let a: i32 = 10; let b = a; let c = a; }
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    assert_eq!(count_edges(&graph, is_move), 0);
}

#[test]
fn test_bool_is_copy() {
    let code = r#"
fn main() {
    let flag: bool = true;
    let f2 = flag;
    let f3 = flag;
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    assert_eq!(count_edges(&graph, is_move), 0);
}

#[test]
fn test_f64_is_copy() {
    let code = r#"
fn main() {
    let x: f64 = 3.14;
    let y = x;
    let z = x;
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    assert_eq!(count_edges(&graph, is_move), 0);
}

// 鈹€鈹€ Borrowing 鈹€鈹€

#[test]
fn test_immutable_borrow() {
    let code = r#"
fn main() {
    let s = String::from("hello");
    let r = &s;
    println!("{}", r);
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    assert!(count_edges(&graph, is_borrow) >= 1);
}

#[test]
fn test_mutable_borrow() {
    let code = r#"
fn main() {
    let mut s = String::from("hello");
    let r = &mut s;
    r.push_str(" world");
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    assert!(count_edges(&graph, is_mut_borrow) >= 1);
}

#[test]
fn test_multiple_borrows() {
    let code = r#"
fn main() {
    let x = 42;
    let r1 = &x;
    let r2 = &x;
    let r3 = &x;
    println!("{} {} {}", r1, r2, r3);
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    assert!(count_edges(&graph, is_borrow) >= 3);
}

// 鈹€鈹€ Function parameters 鈹€鈹€

#[test]
fn test_function_with_params() {
    let code = r#"
fn foo(s: String, n: i32) {
    println!("{} {}", s, n);
}
fn main() {
    foo(String::from("hi"), 42);
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    // Should track function parameters as variables
    assert!(graph.variables.iter().any(|v| v.name == "s"));
    assert!(graph.variables.iter().any(|v| v.name == "n"));
}

// 鈹€鈹€ Scope and drops 鈹€鈹€

#[test]
fn test_nested_scopes() {
    let code = r#"
fn main() {
    let outer = String::from("outer");
    {
        let inner = String::from("inner");
        println!("{}", inner);
    }
    println!("{}", outer);
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    // Both outer and inner should have drop edges
    assert!(count_edges(&graph, is_drop) >= 2);
}

#[test]
fn test_variable_in_scope_has_drop() {
    let code = r#"
fn main() {
    {
        let temp = String::from("temp");
    }
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    assert!(count_edges(&graph, is_drop) >= 1);
    assert!(graph.variables.iter().any(|v| v.name == "temp"));
}

// 鈹€鈹€ Method calls 鈹€鈹€

#[test]
fn test_string_clone_is_not_move() {
    let code = r#"
fn main() {
    let s1 = String::from("hello");
    let s2 = s1.clone();
    let s3 = s1;
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    // s1.clone() doesn't move s1; only s3 = s1 moves
    assert_eq!(count_edges(&graph, is_move), 1);
}

// 鈹€鈹€ Output format tests 鈹€鈹€

#[test]
fn test_mermaid_output_contains_graph_keyword() {
    let code = r#"
fn main() {
    let x = 5;
    let y = x;
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    let out = visualizer::render(&graph, OutputFormat::Mermaid);
    assert!(out.starts_with("`mermaid"));
    assert!(out.ends_with("`\n"));
}

#[test]
fn test_ascii_output_non_empty() {
    let code = r#"
fn main() {
    let s = String::from("test");
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    let out = visualizer::render(&graph, OutputFormat::Ascii);
    assert!(!out.is_empty());
    assert!(out.contains("Ownership"));
}

#[test]
fn test_colored_output_non_empty() {
    let code = r#"fn main() { let x = 1; }"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    let out = visualizer::render(&graph, OutputFormat::Colored);
    assert!(!out.is_empty());
}

// 鈹€鈹€ Chained ownership 鈹€鈹€

#[test]
fn test_chained_moves() {
    let code = r#"
fn main() {
    let a = String::from("a");
    let b = a;
    let c = b;
    let d = c;
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    assert_eq!(count_edges(&graph, is_move), 3);
}

// 鈹€鈹€ Static and const 鈹€鈹€

#[test]
fn test_static_variable_tracked() {
    let code = r#"
static GREETING: &str = "hello";
fn main() {
    println!("{}", GREETING);
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    assert!(graph.variables.iter().any(|v| v.name == "GREETING"));
}

#[test]
fn test_const_variable_tracked() {
    let code = r#"
const MAX: usize = 100;
fn main() {
    let x = MAX;
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    assert!(graph.variables.iter().any(|v| v.name == "MAX"));
}

// 鈹€鈹€ Edge cases 鈹€鈹€

#[test]
fn test_empty_main() {
    let code = r#"fn main() {}"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    assert!(graph.variables.is_empty());
    assert!(graph.edges.is_empty());
}

#[test]
fn test_unused_variable() {
    let code = r#"
fn main() {
    let _unused = String::from("nobody uses me");
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    assert!(graph.variables.iter().any(|v| v.name == "_unused"));
}

#[test]
fn test_multiple_functions() {
    let code = r#"
fn helper(x: String) -> String { x }
fn compute(y: i32) -> i32 { y + 1 }
fn main() {
    let s = helper(String::from("test"));
    let n = compute(5);
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    // Should find variables from all functions
    assert!(graph.variables.iter().any(|v| v.name == "x"));
    assert!(graph.variables.iter().any(|v| v.name == "y"));
    assert!(graph.variables.iter().any(|v| v.name == "s"));
}

// 鈹€鈹€ Variable scoping 鈹€鈹€

#[test]
fn test_shadowing() {
    let code = r#"
fn main() {
    let x = 5;
    let x = String::from("shadow");
    let y = x;
}
"#;
    let file = parse_str(code).unwrap();
    let graph = analyze(&file, "test.rs", code);
    // Both x variables should exist (shadowed)
    let x_count = graph.variables.iter().filter(|v| v.name == "x").count();
    assert!(x_count >= 2);
}
