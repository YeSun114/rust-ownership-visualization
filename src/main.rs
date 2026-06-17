use anyhow::Result;
use clap::{Parser, ValueEnum};
use rust_ownership_viz::{analyzer, visualizer};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "rust-ownership-viz",
    version,
    about = "Rust ownership/borrowing visualizer"
)]
struct Cli {
    #[arg(value_name = "FILE")]
    file: PathBuf,

    #[arg(short = 'o', long, value_enum, default_value_t = OutputFormat::Colored)]
    format: OutputFormat,

    #[arg(short, long)]
    events_only: bool,

    #[arg(short, long)]
    filter: Vec<String>,

    #[arg(long, help = "Render Mermaid output as HTML and open in browser")]
    render: bool,
}

#[derive(Debug, Clone, ValueEnum)]
enum OutputFormat {
    Colored,
    Mermaid,
    Ascii,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    if !cli.file.exists() {
        anyhow::bail!("file not found: {}", cli.file.display());
    }
    if cli.file.extension().is_none_or(|ext| ext != "rs") {
        anyhow::bail!("only .rs files supported: {}", cli.file.display());
    }

    let source = std::fs::read_to_string(&cli.file)?;
    let file_ast = syn::parse_file(&source)?;
    let graph = analyzer::analyze(&file_ast, &cli.file.to_string_lossy(), &source);

    let fmt = if cli.render {
        visualizer::OutputFormat::Mermaid
    } else {
        match cli.format {
            OutputFormat::Colored => visualizer::OutputFormat::Colored,
            OutputFormat::Mermaid => visualizer::OutputFormat::Mermaid,
            OutputFormat::Ascii => visualizer::OutputFormat::Ascii,
        }
    };

    let output = visualizer::render(&graph, fmt);

    if cli.render {
        let html = visualizer::render_html(&output, &cli.file.to_string_lossy());
        let stem = cli
            .file
            .file_stem()
            .map(|s| s.to_string_lossy())
            .unwrap_or_else(|| "output".into());
        let tmp_path = std::env::temp_dir().join(format!("ownership_viz_{}.html", stem));
        std::fs::write(&tmp_path, &html)?;
        eprintln!("HTML written to: {}", tmp_path.display());
        std::process::Command::new("cmd")
            .args([
                "/c",
                "start",
                "",
                &format!("file:///{}", tmp_path.display()),
            ])
            .spawn()?;
    }

    println!("{}", output);
    Ok(())
}
