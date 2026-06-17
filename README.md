# rust-ownership-viz

Rust 所有权/借用关系可视化分析工具。

解析 Rust 源代码文件，分析变量的所有权转移、借用关系，并以多种格式输出可视化结果。

## 功能

- 解析 .rs 文件并构建 AST
- 检测变量间的 **所有权移动** (move)、**不可变借用** (&)、**可变借用** (&mut)
- 追踪作用域边界和 **drop** 事件
- 识别 **Copy 类型**（i32, bool, f64 等）并区分 move/copy 语义
- 分析函数调用中的参数传递
- 多种输出格式：Mermaid 流程图、终端 ASCII 树、彩色终端输出

## 编译

`ash
git clone <repo-url>
cd rust-ownership-viz
cargo build --release
`

## 运行

`ash
# 彩色终端输出（默认）
cargo run -- example.rs

# Mermaid 流程图（可嵌入 Markdown）
cargo run -- example.rs -f mermaid

# ASCII 树状图
cargo run -- example.rs -f ascii

# 仅显示所有权事件
cargo run -- example.rs -e
`

## 输出示例

### Mermaid 输出

``mermaid
graph TD
    title["example.rs - 所有权分析"]

    subgraph scope1["作用域: L1-L5"]
        s1["O s1: String"]
        s2["O s2: String"]
        r1["R r1: &String"]
    end

    s1 -->|"move(L2)"| s2
    s1 -.->|"&(L3)"| r1
    s2 --> DROP_s2["drop(L5)"]
    r1 --> DROP_r1["drop(L5)"]
``

### 彩色终端输出

`
Ownership Analysis example.rs
────────────────────────────────────────────────────────────
Variables total: 3

  [O] s1 [String] L1 | L1-L5
  [O] s2 [String] L2 | L1-L5
  [&] r1 [&String] L3 | L1-L5

Events total: 3

  M L1    s1 --move--> s2
  B L3    s1 --&--> r1
  D L5    s1 dropped
  D L5    s2 dropped
  D L5    r1 dropped
────────────────────────────────────────────────────────────
`

## 项目结构

`
src/
├── main.rs          CLI 入口（clap 参数解析）
├── lib.rs           核心类型定义（Variable, OwnershipEdge, OwnershipGraph）
├── parser.rs        Rust 源码解析（syn AST）
├── analyzer.rs      所有权关系分析（move/borrow/drop 追踪）
└── visualizer.rs    可视化输出（Mermaid / ASCII / 彩色终端）
tests/
└── integration_test.rs  集成测试（22 个场景）
`

## Rust 特性体现

| 特性 | 使用位置 |
|------|---------|
| **所有权 / 借用** | analyzer: Scope 管理、变量追踪 |
| **struct / enum** | lib: Variable, OwnershipEdge, OwnershipGraph |
| **trait** | syn::spanned::Spanned, clap::Parser/ValueEnum |
| **泛型** | HashMap<String, ScopeVar>, Vec<OwnershipEdge> |
| **模式匹配** | analyzer: match AST 节点遍历 |
| **Result 错误处理** | parser: parse_file 返回 Result |
| **单元测试** | 7 个单元测试 + 22 个集成测试 |
| **模块化** | 5 个模块，清晰的职责划分 |

## 测试

`ash
cargo test                # 运行全部 29 个测试
cargo clippy              # 代码质量检查
cargo fmt                 # 代码格式化
`

## 依赖

- [syn](https://crates.io/crates/syn) — Rust 源码解析
- [clap](https://crates.io/crates/clap) — CLI 参数解析
- [colored](https://crates.io/crates/colored) — 终端彩色输出
- [anyhow](https://crates.io/crates/anyhow) — 错误处理
- [quote](https://crates.io/crates/quote) / [proc-macro2](https://crates.io/crates/proc-macro2) — 类型字符串化

## 限制与未来改进

- 当前仅支持简单的 let 绑定和函数参数，不支持复杂解构模式
- 不支持闭包捕获分析
- 不支持完整的类型推断（仅从显式类型标注和字面量推断 Copy）
- 可扩展支持更多可视化后端（如 Graphviz DOT）
