// Host-only Linux fixture for the two Android system calls used by
// MobilePreparationGuard. Never part of the launcher APK.
package android.system;

import java.io.FileDescriptor;
import java.io.IOException;
import java.lang.reflect.Field;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.util.Map;

public final class Os {
    public static final class StructStat {
        public final long st_dev, st_ino;
        StructStat(long dev, long ino) { st_dev = dev; st_ino = ino; }
    }

    public static void rename(String from, String to) throws IOException {
        Files.move(Paths.get(from), Paths.get(to), StandardCopyOption.REPLACE_EXISTING,
                StandardCopyOption.ATOMIC_MOVE);
    }

    public static StructStat fstat(FileDescriptor descriptor) throws Exception {
        Field field = FileDescriptor.class.getDeclaredField("fd");
        field.setAccessible(true);
        Map<String, Object> info = Files.readAttributes(
                Paths.get("/proc/self/fd/" + field.getInt(descriptor)), "unix:dev,ino");
        return new StructStat(((Number) info.get("dev")).longValue(), ((Number) info.get("ino")).longValue());
    }
}
