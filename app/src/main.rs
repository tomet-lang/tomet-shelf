use anyhow::{Context, Result};
use clap::Parser;
use std::fs;
use std::sync::Arc;
use tracing::info;
use tracing_subscriber::{EnvFilter, fmt};

mod cli;

use cli::{Cli, Commands};
use tomet_shelf_assets::ASSETS;
use tomet_shelf_headless::book;
use tomet_shelf_headless::config::BookConfig;

#[tokio::main]
async fn main() -> Result<()> {
    fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Build { dir, dest, strict } => {
            let (src_dir, out_dir, config) = resolve_build_paths(&dir, dest)?;

            let report = book::build_book(&src_dir, &out_dir, &config, &ASSETS, false)?;

            if strict && !report.failures.is_empty() {
                for failure in &report.failures {
                    eprintln!("  {}: {}", failure.rel_path, failure.error);
                }
                anyhow::bail!(
                    "{} document(s) failed to build (--strict)",
                    report.failures.len()
                );
            }
        }
        Commands::Serve {
            dir,
            dest,
            host,
            port,
        } => {
            let (src_dir, out_dir, config) = resolve_build_paths(&dir, dest)?;

            tomet_shelf_headless::run_dev_server(
                src_dir,
                out_dir,
                config,
                Arc::new(ASSETS),
                host,
                port,
            )
            .await?;
        }
        Commands::Init { dir, title } => {
            if let Some(existing) = BookConfig::resolve_path_for_dir(&dir)? {
                anyhow::bail!("Configuration already exists: {}", existing.display());
            }
            let target_file = BookConfig::preferred_path_for_dir(&dir)?;

            let book_title = title.unwrap_or_else(|| {
                dir.file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("My Book")
                    .to_string()
            });

            let template = build_init_template(&book_title);

            if let Some(parent) = target_file.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&target_file, template)?;
            info!("Created configuration: {}", target_file.display());
        }
    }

    Ok(())
}

fn build_init_template(book_title: &str) -> String {
    let escaped_title = book_title.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        r#"::kind(shelf)

book {{
  title: "{escaped_title}"
  lang:  ja
  dest:  dist
}}

ui {{
  rail_title:   "{escaped_title}"
  default_view: book

  hero_chips: (
    (parent, label: "所属")
    (type.list-a, label: "ファン")
    (type.element-a)
    (birth, format: "birthday")
  )
}}

build {{
  exclude: (
    "00-09 System/01 Apps"
  )
}}
"#
    )
}

fn resolve_build_paths(
    dir: &std::path::Path,
    dest: Option<std::path::PathBuf>,
) -> Result<(std::path::PathBuf, std::path::PathBuf, BookConfig)> {
    let config = BookConfig::load_from_dir(dir)?;
    let src_dir = dir
        .canonicalize()
        .context("Failed to find source directory")?;
    let out_dir = dest.unwrap_or_else(|| src_dir.join(&config.book.dest));
    Ok((src_dir, out_dir, config))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn init_template_parses_as_valid_shelf_ctmt() {
        let template = build_init_template(r#"My "Book""#);
        let cfg = BookConfig::load_from_str(&template).unwrap();
        assert_eq!(cfg.book.title, r#"My "Book""#);
        assert_eq!(cfg.book.lang, "ja");
        assert_eq!(cfg.book.dest, PathBuf::from("dist"));
        assert_eq!(cfg.ui.rail_title.as_deref(), Some(r#"My "Book""#));
        assert_eq!(cfg.ui.default_view, "book");
        assert_eq!(cfg.ui.hero_chips.len(), 4);
        assert_eq!(cfg.ui.hero_chips[0].key, "parent");
        assert_eq!(cfg.ui.hero_chips[0].label.as_deref(), Some("所属"));
        assert_eq!(cfg.ui.hero_chips[2].key, "type.element-a");
        assert_eq!(cfg.ui.hero_chips[3].format.as_deref(), Some("birthday"));
        assert_eq!(cfg.build.exclude, vec!["00-09 System/01 Apps"]);
    }
}
