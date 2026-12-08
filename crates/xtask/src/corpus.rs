use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

use crate::corpus_fetch;
use crate::corpus_run;

const SOURCES: &str = "corpus/sources.toml";
const EXPECTED: &str = "corpus/expected.tsv";
const DEFAULT_DIR: &str = ".corpus";
const DEFAULT_TIMEOUT_SECONDS: u64 = 60;
const REPORT_HEADER: &str = "source\tpath\toutcome\tpages\tbytes\tms";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub name: String,
    pub url: String,
    pub commit: String,
    pub path: String,
    pub license: String,
    pub provenance: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub source: String,
    pub path: String,
    pub outcome: String,
    pub pages: usize,
    pub bytes: usize,
    pub milliseconds: u128,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Options {
    pub dir: Option<PathBuf>,
    pub report: Option<PathBuf>,
    pub timeout: Duration,
    pub update: bool,
}

/// Reads the `[[source]]` tables of `corpus/sources.toml`, which hold only string values.
pub fn parse_sources(text: &str) -> Result<Vec<Source>, String> {
    let mut tables: Vec<BTreeMap<String, String>> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        let at = index + 1;
        if line.is_empty() {
            continue;
        }
        if line == "[[source]]" {
            tables.push(BTreeMap::new());
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("line {at}: expected `key = \"value\"` or `[[source]]`"))?;
        let value = value
            .trim()
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
            .filter(|inner| !inner.contains(['"', '\\']))
            .ok_or_else(|| format!("line {at}: a value is a string without quotes or escapes"))?;
        let table = tables
            .last_mut()
            .ok_or_else(|| format!("line {at}: a key comes before the first [[source]]"))?;
        if table
            .insert(key.trim().to_owned(), value.to_owned())
            .is_some()
        {
            return Err(format!("line {at}: {} is set twice", key.trim()));
        }
    }
    let sources = tables
        .into_iter()
        .map(source_of)
        .collect::<Result<Vec<_>, _>>()?;
    let mut names: Vec<&str> = sources.iter().map(|source| source.name.as_str()).collect();
    names.sort_unstable();
    if names.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err("two sources share a name".into());
    }
    Ok(sources)
}

fn source_of(mut table: BTreeMap<String, String>) -> Result<Source, String> {
    let mut field = |key: &str| {
        table
            .remove(key)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("a source needs a non-empty {key}"))
    };
    let source = Source {
        name: field("name")?,
        url: field("url")?,
        commit: field("commit")?,
        path: field("path")?,
        license: field("license")?,
        provenance: field("provenance")?,
    };
    if let Some(unknown) = table.keys().next() {
        return Err(format!(
            "source {} has an unknown key {unknown}",
            source.name
        ));
    }
    let name_ok = source
        .name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    let commit_ok =
        source.commit.len() == 40 && source.commit.chars().all(|c| c.is_ascii_hexdigit());
    let path_ok = !source.path.starts_with('/')
        && source
            .path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..");
    if !name_ok {
        return Err(format!(
            "source name {} is not lowercase letters, digits, and hyphens",
            source.name
        ));
    }
    if !source.url.starts_with("https://") {
        return Err(format!("source {} needs an https URL", source.name));
    }
    if !commit_ok {
        return Err(format!(
            "source {} needs a full 40 digit commit",
            source.name
        ));
    }
    if !path_ok {
        return Err(format!(
            "source {} needs a relative path inside the repository",
            source.name
        ));
    }
    Ok(source)
}

/// The tab separated report, with a header line and one row per file.
pub fn report_text(rows: &[Row]) -> String {
    let mut text = format!("{REPORT_HEADER}\n");
    for row in rows {
        text.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\n",
            row.source, row.path, row.outcome, row.pages, row.bytes, row.milliseconds
        ));
    }
    text
}

/// The sorted expectations file: source, path, and outcome of every row, one line each.
pub fn expected_text(rows: &[Row]) -> String {
    let mut lines: Vec<String> = rows
        .iter()
        .map(|row| format!("{}\t{}\t{}\n", row.source, row.path, row.outcome))
        .collect();
    lines.sort();
    lines.concat()
}

/// Lists every way the actual outcomes differ from the expected ones.
pub fn differences(expected: &str, rows: &[Row]) -> Vec<String> {
    let mut wanted: BTreeMap<(&str, &str), &str> = BTreeMap::new();
    for line in expected.lines().filter(|line| !line.is_empty()) {
        let mut fields = line.splitn(3, '\t');
        if let (Some(source), Some(path), Some(outcome)) =
            (fields.next(), fields.next(), fields.next())
        {
            wanted.insert((source, path), outcome);
        }
    }
    let mut problems = Vec::new();
    let expected_rows = expected.lines().filter(|line| !line.is_empty()).count();
    if rows.is_empty() {
        problems.push("count: no PDF was read".to_owned());
    } else if rows.len() != expected_rows {
        problems.push(format!(
            "count: read {} PDFs but {EXPECTED} has {expected_rows} rows",
            rows.len()
        ));
    }
    for row in rows {
        match wanted.remove(&(row.source.as_str(), row.path.as_str())) {
            Some(outcome) if outcome == row.outcome => {}
            Some(outcome) => problems.push(format!(
                "changed: {}/{}: expected {outcome}, got {}",
                row.source, row.path, row.outcome
            )),
            None => problems.push(format!(
                "new: {}/{}: got {}",
                row.source, row.path, row.outcome
            )),
        }
    }
    for ((source, path), outcome) in wanted {
        problems.push(format!("missing: {source}/{path}: expected {outcome}"));
    }
    problems
}

/// Reads the options after `corpus`: `--update`, `--dir`, `--report`, and `--timeout`.
pub fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        dir: None,
        report: None,
        timeout: Duration::from_secs(DEFAULT_TIMEOUT_SECONDS),
        update: false,
    };
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--update" => options.update = true,
            "--dir" => options.dir = Some(PathBuf::from(value()?)),
            "--report" => options.report = Some(PathBuf::from(value()?)),
            "--timeout" => {
                let seconds = value()?
                    .parse::<u64>()
                    .map_err(|_| "--timeout needs a whole number of seconds".to_owned())?;
                options.timeout = Duration::from_secs(seconds);
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    Ok(options)
}

fn load_sources(workspace_root: &Path) -> Result<Vec<Source>, Box<dyn Error>> {
    let text = fs::read_to_string(workspace_root.join(SOURCES))?;
    Ok(parse_sources(&text).map_err(|problem| format!("{SOURCES}: {problem}"))?)
}

/// Fetches every pinned source into `--dir`, which defaults to `.corpus`.
pub fn fetch(workspace_root: &Path, args: &[String]) -> Result<Vec<String>, Box<dyn Error>> {
    let options = parse_options(args)?;
    let dir = options
        .dir
        .unwrap_or_else(|| workspace_root.join(DEFAULT_DIR));
    for source in load_sources(workspace_root)? {
        corpus_fetch::fetch(&source, &dir.join(&source.name))?;
    }
    Ok(Vec::new())
}

/// Runs pdfleaf over every PDF of the fetched sources and compares the outcomes with
/// `corpus/expected.tsv`, or rewrites that file with `--update`.
pub fn run(workspace_root: &Path, args: &[String]) -> Result<Vec<String>, Box<dyn Error>> {
    let options = parse_options(args)?;
    let dir = options
        .dir
        .clone()
        .unwrap_or_else(|| workspace_root.join(DEFAULT_DIR));
    let sources = load_sources(workspace_root)?;
    let mut rows = Vec::new();
    for source in &sources {
        let root = dir.join(&source.name);
        if !root.join(&source.path).is_dir() {
            return Err(format!(
                "source {} is not fetched into {}, run `mise run corpus-fetch`",
                source.name,
                root.display()
            )
            .into());
        }
        rows.extend(corpus_run::run_source(source, &root, options.timeout)?);
    }
    let report = options.report.unwrap_or_else(|| dir.join("report.tsv"));
    fs::write(&report, report_text(&rows))?;
    let total: u128 = rows.iter().map(|row| row.milliseconds).sum();
    eprintln!(
        "corpus: {} files, {} ms of reading, report in {}",
        rows.len(),
        total,
        report.display()
    );
    let expected_path = workspace_root.join(EXPECTED);
    if options.update {
        fs::write(&expected_path, expected_text(&rows))?;
        return Ok(Vec::new());
    }
    let expected = fs::read_to_string(&expected_path)?;
    Ok(differences(&expected, &rows))
}

#[cfg(test)]
#[path = "corpus.test.rs"]
mod tests;
