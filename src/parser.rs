//! 解析器模块：读取 .rs 文件并使用 syn 解析为 AST

use anyhow::{Context, Result};
use std::path::Path;

/// 解析一个 Rust 源文件，返回 syn 的 File AST
pub fn parse_file(path: &Path) -> Result<syn::File> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("无法读取文件: {}", path.display()))?;

    let file = syn::parse_file(&content)
        .with_context(|| format!("无法解析 Rust 源文件: {}", path.display()))?;

    Ok(file)
}

/// 从字符串内容解析（用于测试）
pub fn parse_str(source: &str) -> Result<syn::File> {
    syn::parse_file(source).context("无法解析 Rust 代码字符串")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple() {
        let code = r#"fn main() { let x = 1; }"#;
        let result = parse_str(code);
        assert!(result.is_ok());
        let file = result.unwrap();
        assert_eq!(file.items.len(), 1);
    }

    #[test]
    fn test_parse_invalid() {
        let code = "fn main( { }";
        let result = parse_str(code);
        assert!(result.is_err());
    }
}
