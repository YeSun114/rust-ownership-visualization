//! Rust 所有权可视化分析工具
//!
//! 解析 Rust 源代码文件，分析其中变量的所有权转移、借用关系，
//! 并以 Mermaid 流程图或终端 ASCII 图的形式输出可视化结果。

pub mod analyzer;
pub mod parser;
pub mod visualizer;

/// 表示一个变量的信息
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variable {
    /// 变量名
    pub name: String,
    /// 变量类型（如果能推断）
    pub var_type: Option<String>,
    /// 定义所在行号
    pub defined_at: usize,
    /// 所属作用域的唯一 ID
    pub scope_id: usize,
    /// 变量在该作用域中最后被使用的行号
    pub last_used_at: usize,
    /// 是否是 Copy 类型（基本类型）
    pub is_copy: bool,
    /// 是否是引用类型
    pub is_reference: bool,
    /// 引用的目标变量名（如果是引用）
    pub ref_target: Option<String>,
}

/// 所有权转移/借用的边类型
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnershipEdge {
    /// 所有权移动
    Move {
        from: String,
        to: String,
        line: usize,
    },
    /// 不可变借用
    ImmutableBorrow {
        from: String,
        to: String,
        line: usize,
    },
    /// 可变借用
    MutableBorrow {
        from: String,
        to: String,
        line: usize,
    },
    /// 变量在 scope 结束时被 drop
    Drop { var: String, line: usize },
    /// 函数调用：参数传递
    FunctionCall {
        caller_var: String,
        func_name: String,
        arg_vars: Vec<String>,
        line: usize,
    },
}

/// 所有权关系图
#[derive(Debug, Clone)]
pub struct OwnershipGraph {
    /// 所有变量
    pub variables: Vec<Variable>,
    /// 所有权/借用边
    pub edges: Vec<OwnershipEdge>,
    /// 作用域信息：(scope_id, start_line, end_line)
    pub scopes: Vec<(usize, usize, usize)>,
    /// 源文件路径
    pub file_path: String,
}

impl OwnershipGraph {
    /// 创建一个空的所有权图
    pub fn new(file_path: &str) -> Self {
        Self {
            variables: Vec::new(),
            edges: Vec::new(),
            scopes: Vec::new(),
            file_path: file_path.to_string(),
        }
    }
}

/// Copy 类型判断：基本类型都是 Copy
fn is_copy_type(type_name: &str) -> bool {
    matches!(
        type_name,
        "i8" | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "isize"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "usize"
            | "f32"
            | "f64"
            | "bool"
            | "char"
            | "&str"
    )
}
