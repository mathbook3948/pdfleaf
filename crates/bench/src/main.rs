use std::fs;
use std::hint::black_box;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;
use std::time::Instant;

const USAGE: &str = "usage: pdfleaf-bench text <file.pdf> | once <file.pdf> | time <file.pdf> <min_runs> <target_seconds> | texts <out_dir> <file.pdf>... | noop";
const RUN_LIMIT: Duration = Duration::from_secs(120);

fn convert(bytes: &[u8]) -> Result<String, pdfleaf::Error> {
    let document = pdfleaf::Document::from_bytes(black_box(bytes))?;
    document.markdown(..)
}

fn median(sorted: &[f64]) -> f64 {
    let middle = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[middle]
    } else {
        (sorted[middle - 1] + sorted[middle]) / 2.0
    }
}

fn time(bytes: &[u8], min_runs: usize, target: Duration) -> Result<String, pdfleaf::Error> {
    let warmup = Instant::now();
    let mut output_bytes = black_box(convert(bytes)?).len();
    let first_ms = warmup.elapsed().as_secs_f64() * 1000.0;
    let mut millis = Vec::new();
    let mut spent = Duration::ZERO;
    while (millis.len() < min_runs || spent < target) && spent < RUN_LIMIT {
        let start = Instant::now();
        output_bytes = black_box(convert(bytes)?).len();
        let elapsed = start.elapsed();
        spent += elapsed;
        millis.push(elapsed.as_secs_f64() * 1000.0);
    }
    millis.sort_by(f64::total_cmp);
    Ok(format!(
        "{{\"median_ms\":{:.3},\"min_ms\":{:.3},\"first_ms\":{first_ms:.3},\"runs\":{},\"output_bytes\":{output_bytes}}}",
        median(&millis),
        millis[0],
        millis.len()
    ))
}

fn peak() -> Option<String> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let kib = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))?
        .trim()
        .trim_end_matches("kB")
        .trim()
        .parse::<u64>()
        .ok()?;
    Some(format!("{{\"peak_rss_kib\":{kib}}}"))
}

fn texts(out_dir: &str, files: &[String]) -> Result<(), String> {
    fs::create_dir_all(out_dir).map_err(|error| format!("{out_dir}: {error}"))?;
    for file in files {
        let path = Path::new(file);
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(file);
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or(file);
        let start = Instant::now();
        let outcome = fs::read(path)
            .map_err(|error| error.to_string())
            .and_then(|bytes| convert(&bytes).map_err(|error| error.to_string()))
            .and_then(|markdown| {
                fs::write(Path::new(out_dir).join(format!("{stem}.md")), markdown)
                    .map_err(|error| error.to_string())
            });
        let millis = start.elapsed().as_secs_f64() * 1000.0;
        let error = match outcome {
            Ok(()) => "null".to_string(),
            Err(message) => format!("\"{}\"", message.replace('"', "'").replace('\n', " ")),
        };
        println!("{{\"file\":\"{name}\",\"error\":{error},\"ms\":{millis:.3}}}");
    }
    Ok(())
}

fn run(arguments: &[String]) -> Result<Option<String>, String> {
    let read = |path: &String| fs::read(path).map_err(|error| format!("{path}: {error}"));
    let failed = |error: pdfleaf::Error| error.to_string();
    match arguments {
        [mode, out_dir, files @ ..] if mode == "texts" => {
            texts(out_dir, files)?;
            Ok(None)
        }
        [mode] if mode == "noop" => Ok(peak()),
        [mode, path] if mode == "once" => {
            black_box(convert(&read(path)?).map_err(failed)?);
            Ok(peak())
        }
        [mode, path] if mode == "text" => {
            let markdown = convert(&read(path)?).map_err(failed)?;
            std::io::stdout()
                .write_all(markdown.as_bytes())
                .map_err(|error| error.to_string())?;
            Ok(None)
        }
        [mode, path, min_runs, target] if mode == "time" => {
            let min_runs = min_runs
                .parse::<usize>()
                .ok()
                .filter(|runs| *runs > 0)
                .ok_or("min_runs must be a positive integer")?;
            let target = target
                .parse::<f64>()
                .map_err(|_| "target_seconds must be a number")?;
            time(&read(path)?, min_runs, Duration::from_secs_f64(target))
                .map(Some)
                .map_err(failed)
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(line) => {
            if let Some(line) = line {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}
