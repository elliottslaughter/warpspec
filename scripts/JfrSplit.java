// Splits TLC's JFR execution samples into where the time goes
//
// usage: java scripts/JfrSplit.java <recording.jfr> (`cargo xtask tlc profile` runs it)
// The JRE on `code` ships jdk.jfr but no `jfr` CLI, so this reads the recording
// through the consumer API. Each sample goes to the first category whose
// pattern matches a frame, searching from the top of the stack, so a fingerprint
// computed inside next-state evaluation counts as fingerprinting
import java.nio.file.Path;
import java.util.*;
import jdk.jfr.consumer.*;

public class JfrSplit {
    // order matters: the first matching category, from the top frame down, wins
    static final String[][] CATS = {
        {"fingerprint set (FPSet)", "tlc2.tool.fp."},
        {"fingerprint hashing (FP64, Value.fingerPrint)", "tlc2.util.FP64", "fingerPrint"},
        {"state queue", "tlc2.tool.queue."},
        {"invariant and constraint checks", "isInModel", "isGoodState", "isValid", "checkInvariant", "isInActions"},
        {"next-state evaluation", "getNextStates", "tlc2.tool.impl.", "tlc2.value."},
        {"trace file (parent pointers)", "TLCTrace"},
    };

    public static void main(String[] args) throws Exception {
        Map<String, Long> cat = new LinkedHashMap<>();
        Map<String, Long> top = new HashMap<>();
        long total = 0;
        for (RecordedEvent e : RecordingFile.readAllEvents(Path.of(args[0]))) {
            if (!e.getEventType().getName().equals("jdk.ExecutionSample")) {
                continue;
            }

            RecordedStackTrace st = e.getStackTrace();
            if (st == null || st.getFrames().isEmpty()) {
                continue;
            }

            total++;
            List<RecordedFrame> frames = st.getFrames();
            RecordedFrame f0 = frames.get(0);
            String topName = f0.getMethod().getType().getName() + "." + f0.getMethod().getName();
            top.merge(topName, 1L, Long::sum);
            String hit = "other";
            outer:
            for (RecordedFrame f : frames) {
                String name = f.getMethod().getType().getName() + "." + f.getMethod().getName();
                for (String[] c : CATS) {
                    for (int i = 1; i < c.length; i++) {
                        if (name.contains(c[i])) {
                            hit = c[0];
                            break outer;
                        }
                    }
                }
            }

            cat.merge(hit, 1L, Long::sum);
        }

        System.out.printf("samples %d%n%n| category | share |%n|---|---:|%n", total);
        final long t = total;
        cat.entrySet().stream().sorted((a, b) -> Long.compare(b.getValue(), a.getValue()))
            .forEach(x -> System.out.printf("| %s | %.1f%% |%n", x.getKey(), 100.0 * x.getValue() / t));
        System.out.printf("%n| top frame (self time) | share |%n|---|---:|%n");
        top.entrySet().stream().sorted((a, b) -> Long.compare(b.getValue(), a.getValue())).limit(20)
            .forEach(x -> System.out.printf("| `%s` | %.1f%% |%n", x.getKey(), 100.0 * x.getValue() / t));
    }
}
