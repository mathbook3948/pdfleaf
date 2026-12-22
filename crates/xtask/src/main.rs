mod cmap_data;
mod commits;
mod corpus;
mod corpus_fetch;
mod corpus_run;
mod docs;
mod forbidden_chars;
mod hooks;
mod readme;
mod standard_metrics;
mod systems;
mod unicode_tables;

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let guard = args.first().cloned().unwrap_or_default();
    let argument = args.get(1).cloned();
    let rest = args.get(1..).unwrap_or_default();

    let violations = match guard.as_str() {
        "commit-msg" => commits::check_message(&workspace_root, argument.as_deref()),
        "commits" => commits::check_range(&workspace_root, argument.as_deref()),
        "forbidden-chars" => forbidden_chars::run(&workspace_root),
        "docs" => docs::check(&workspace_root),
        "docs-write" => docs::write(&workspace_root),
        "hooks" => hooks::check(&workspace_root),
        "readme" => readme::check(&workspace_root),
        "systems" => systems::run(&workspace_root),
        "corpus" => corpus::run(&workspace_root, rest),
        "corpus-fetch" => corpus::fetch(&workspace_root, rest),
        "unicode-tables" => unicode_tables::run(&workspace_root, rest),
        "cmap-data" => match (argument.as_deref(), args.get(2)) {
            (Some(cmaps), Some(mappings)) => {
                cmap_data::write(&workspace_root, Path::new(cmaps), Path::new(mappings))
            }
            _ => Err("usage: xtask cmap-data <cmap-resources> <mapping-resources-pdf>".into()),
        },
        "standard-metrics" => match argument.as_deref() {
            Some(afm_dir) => standard_metrics::write(&workspace_root, Path::new(afm_dir)),
            None => Err("usage: xtask standard-metrics <afm-dir>".into()),
        },
        _ => {
            eprintln!(
                "usage: xtask <commit-msg|commits|forbidden-chars|docs|docs-write|hooks|readme|systems|corpus|corpus-fetch|cmap-data|standard-metrics|unicode-tables>"
            );
            return ExitCode::from(2);
        }
    };

    match violations {
        Ok(violations) if violations.is_empty() => ExitCode::SUCCESS,
        Ok(violations) => {
            for violation in violations {
                eprintln!("{guard}: {violation}");
            }
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{guard}: {error}");
            ExitCode::FAILURE
        }
    }
}
