import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { basename, dirname, extname, join } from "node:path";
import { pathToFileURL } from "node:url";

const USAGE =
  "usage: pdfjs_worker.mjs text <file.pdf> | once <file.pdf> | time <file.pdf> <min_runs> <target_seconds> | texts <out_dir> <file.pdf>... | noop";
const RUN_LIMIT_SECONDS = 120;
const SINGLE_RUN_AFTER_MS = 30000;

const require = createRequire(import.meta.url);
const root = dirname(require.resolve("pdfjs-dist/package.json"));
const pdfjs = await import(pathToFileURL(join(root, "legacy/build/pdf.mjs")).href);
const directory = (name) => join(root, name) + "/";

async function convert(data) {
  const task = pdfjs.getDocument({
    data: new Uint8Array(data),
    cMapUrl: directory("cmaps"),
    cMapPacked: true,
    standardFontDataUrl: directory("standard_fonts"),
    verbosity: 0,
  });
  const document = await task.promise;
  const pages = [];
  for (let number = 1; number <= document.numPages; number++) {
    const page = await document.getPage(number);
    const content = await page.getTextContent();
    pages.push(content.items.map((item) => item.str + (item.hasEOL ? "\n" : "")).join(""));
    page.cleanup();
  }
  await task.destroy();
  return pages.join("\n\n");
}

function peak() {
  try {
    const status = readFileSync("/proc/self/status", "utf8");
    const line = status.split("\n").find((entry) => entry.startsWith("VmHWM:"));
    console.log(JSON.stringify({ peak_rss_kib: Number(line.split(/\s+/)[1]) }));
  } catch {}
}

function median(sorted) {
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

async function timed(data, minRuns, targetSeconds) {
  let start = performance.now();
  let outputBytes = Buffer.byteLength(await convert(data));
  const firstMs = performance.now() - start;
  const millis = [];
  if (firstMs > SINGLE_RUN_AFTER_MS) {
    millis.push(firstMs);
  } else {
    let spent = 0;
    while ((millis.length < minRuns || spent < targetSeconds) && spent < RUN_LIMIT_SECONDS) {
      start = performance.now();
      outputBytes = Buffer.byteLength(await convert(data));
      const elapsed = (performance.now() - start) / 1000;
      spent += elapsed;
      millis.push(elapsed * 1000);
    }
  }
  millis.sort((a, b) => a - b);
  const round = (value) => Math.round(value * 1000) / 1000;
  return {
    median_ms: round(median(millis)),
    min_ms: round(millis[0]),
    first_ms: round(firstMs),
    runs: millis.length,
    output_bytes: outputBytes,
  };
}

async function texts(outDir, files) {
  mkdirSync(outDir, { recursive: true });
  for (const file of files) {
    const record = { file: basename(file), error: null };
    const start = performance.now();
    try {
      const markdown = await convert(readFileSync(file));
      writeFileSync(join(outDir, basename(file, extname(file)) + ".md"), markdown);
    } catch (error) {
      record.error = String(error).slice(0, 200);
    }
    record.ms = Math.round((performance.now() - start) * 1000) / 1000;
    console.log(JSON.stringify(record));
  }
}

async function main(args) {
  const [mode, path] = args;
  if (mode === "texts" && args.length >= 2) {
    await texts(path, args.slice(2));
    return 0;
  }
  if (mode === "noop" && args.length === 1) {
    peak();
    return 0;
  }
  if (!path) {
    console.error(USAGE);
    return 2;
  }
  const data = readFileSync(path);
  if (mode === "text") {
    process.stdout.write(await convert(data));
    return 0;
  }
  if (mode === "once") {
    await convert(data);
    peak();
    return 0;
  }
  if (mode === "time" && args.length === 4) {
    console.log(JSON.stringify(await timed(data, Number(args[2]), Number(args[3]))));
    return 0;
  }
  console.error(USAGE);
  return 2;
}

process.exit(await main(process.argv.slice(2)));
