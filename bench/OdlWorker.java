import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.logging.Level;
import java.util.logging.Logger;
import org.opendataloader.pdf.api.Config;
import org.opendataloader.pdf.api.OpenDataLoaderPDF;

public final class OdlWorker {
    private static final String USAGE =
        "usage: OdlWorker text <file.pdf> | once <file.pdf> | time <file.pdf> <min_runs> <target_seconds> | texts <out_dir> <file.pdf>... | noop";
    private static final double RUN_LIMIT_SECONDS = 120;
    private static final double SINGLE_RUN_AFTER_MS = 30000;

    private static void process(String file, Path outputFolder) throws IOException {
        Config config = new Config();
        config.setGenerateJSON(false);
        config.setGenerateMarkdown(true);
        config.setImageOutput("off");
        config.setOutputFolder(outputFolder.toString());
        OpenDataLoaderPDF.processFile(file, config);
    }

    private static String convert(String file, Path outputFolder) throws IOException {
        process(file, outputFolder);
        String name = Path.of(file).getFileName().toString().replaceAll("\\.pdf$", ".md");
        return Files.readString(outputFolder.resolve(name), StandardCharsets.UTF_8);
    }

    private static void peak() {
        try {
            for (String line : Files.readAllLines(Path.of("/proc/self/status"))) {
                if (line.startsWith("VmHWM:")) {
                    String[] fields = line.trim().split("\\s+");
                    System.out.println("{\"peak_rss_kib\":" + fields[1] + "}");
                }
            }
        } catch (IOException ignored) {
        }
    }

    private static double median(List<Double> sorted) {
        int middle = sorted.size() / 2;
        return sorted.size() % 2 == 1 ? sorted.get(middle) : (sorted.get(middle - 1) + sorted.get(middle)) / 2;
    }

    private static void time(String file, Path outputFolder, int minRuns, double targetSeconds) throws IOException {
        long start = System.nanoTime();
        int outputBytes = convert(file, outputFolder).getBytes(StandardCharsets.UTF_8).length;
        double firstMs = (System.nanoTime() - start) / 1e6;
        List<Double> millis = new ArrayList<>();
        if (firstMs > SINGLE_RUN_AFTER_MS) {
            millis.add(firstMs);
        } else {
            double spent = 0;
            while ((millis.size() < minRuns || spent < targetSeconds) && spent < RUN_LIMIT_SECONDS) {
                start = System.nanoTime();
                outputBytes = convert(file, outputFolder).getBytes(StandardCharsets.UTF_8).length;
                double elapsed = (System.nanoTime() - start) / 1e9;
                spent += elapsed;
                millis.add(elapsed * 1000);
            }
        }
        Collections.sort(millis);
        System.out.printf(
            java.util.Locale.ROOT,
            "{\"median_ms\":%.3f,\"min_ms\":%.3f,\"first_ms\":%.3f,\"runs\":%d,\"output_bytes\":%d}%n",
            median(millis), millis.get(0), firstMs, millis.size(), outputBytes);
    }

    private static void texts(Path outputFolder, String[] files) throws IOException {
        Files.createDirectories(outputFolder);
        for (String file : files) {
            String error = null;
            long start = System.nanoTime();
            try {
                process(file, outputFolder);
            } catch (Exception | StackOverflowError | OutOfMemoryError failure) {
                error = String.valueOf(failure).replace("\"", "'").replace("\n", " ");
                error = error.substring(0, Math.min(error.length(), 200));
            }
            double ms = (System.nanoTime() - start) / 1e6;
            System.out.printf(
                java.util.Locale.ROOT,
                "{\"file\":\"%s\",\"error\":%s,\"ms\":%.3f}%n",
                Path.of(file).getFileName(), error == null ? "null" : "\"" + error + "\"", ms);
        }
    }

    private static int run(String[] args) throws IOException {
        if (args.length >= 2 && args[0].equals("texts")) {
            texts(Path.of(args[1]), java.util.Arrays.copyOfRange(args, 2, args.length));
            return 0;
        }
        if (args.length == 1 && args[0].equals("noop")) {
            Class<?> loaded = OpenDataLoaderPDF.class;
            peak();
            return loaded == null ? 1 : 0;
        }
        if (args.length < 2) {
            System.err.println(USAGE);
            return 2;
        }
        Path outputFolder = Files.createTempDirectory("odl-bench");
        try {
            switch (args[0]) {
                case "text" -> System.out.write(convert(args[1], outputFolder).getBytes(StandardCharsets.UTF_8));
                case "once" -> {
                    convert(args[1], outputFolder);
                    peak();
                }
                case "time" -> {
                    if (args.length != 4) {
                        System.err.println(USAGE);
                        return 2;
                    }
                    time(args[1], outputFolder, Integer.parseInt(args[2]), Double.parseDouble(args[3]));
                }
                default -> {
                    System.err.println(USAGE);
                    return 2;
                }
            }
            System.out.flush();
            return 0;
        } finally {
            try (var files = Files.walk(outputFolder)) {
                files.sorted(Collections.reverseOrder()).forEach(path -> path.toFile().delete());
            }
        }
    }

    public static void main(String[] args) throws IOException {
        Logger.getLogger("").setLevel(Level.SEVERE);
        int status = run(args);
        OpenDataLoaderPDF.shutdown();
        System.exit(status);
    }
}
