package io.github.nassct.ierecomp

import android.system.Os
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream

/**
 * Only the exact edition explicitly chosen by the player may be installed.
 * A request marker survives activity/process recreation for first-time
 * preparation recovery. It deliberately grants NO replacement permission.
 */
internal data class PreparationRequest(val kitSha: String, val code: String) {
    fun valid(): Boolean = kitSha.matches(Regex("[0-9a-f]{64}")) &&
        (GameCatalog.lookup(code) != null || ModuleManifest.is3dsGameCode(code))

    fun matches(kit: PrepareKit, manifest: ModuleManifest): Boolean =
        valid() && kit.fingerprint() == kitSha && manifest.gameCode == code
}

internal class MobilePreparationGuard(noBackupRoot: File, private val filesRoot: File) {
    private val marker = File(noBackupRoot, "preparation-request")
    private val part = File(noBackupRoot, "preparation-request.part")
    private val statusRecord = File(filesRoot, "preparation.status")
    @Volatile private var invalidated = false

    /** No URI, cartridge bytes, module content, or replacement approval is persisted. */
    @Synchronized fun record(request: PreparationRequest) {
        require(request.valid())
        writeMarker("1\n" + request.kitSha + "\n" + request.code + "\n")
        invalidated = false
    }

    /** Cancel blocks recovery immediately; persist an invalid marker on a
     * worker as well, so later startup does not consume cancelled output. */
    fun invalidateLocal() { invalidated = true }
    @Synchronized fun invalidate() {
        invalidated = true
        writeMarker("0\n")
    }

    private fun writeMarker(text: String) {
        if (!marker.parentFile!!.isDirectory && !marker.parentFile!!.mkdirs())
            throw java.io.IOException("Cannot record preparation request")
        try {
            FileOutputStream(part).use { out ->
                out.write(text.toByteArray(Charsets.US_ASCII))
                out.fd.sync()
            }
            Os.rename(part.absolutePath, marker.absolutePath)
        } finally { part.delete() }
    }

    fun request(): PreparationRequest? = try {
        if (invalidated || !marker.isFile || marker.length() != 72L) null else {
            // Fixed 2 + 65 + 5 = 72 bytes; validate again after the bounded read.
            val bytes = ByteArray(72)
            val read = FileInputStream(marker).use { input ->
                var offset = 0
                while (offset < bytes.size) {
                    val count = input.read(bytes, offset, bytes.size - offset)
                    if (count <= 0) break
                    offset += count
                }
                offset == bytes.size && input.read() == -1
            }
            val lines = String(bytes, Charsets.US_ASCII).split("\n")
            if (!read || lines.size != 4 || lines[0] != "1" || lines[3].isNotEmpty()) null
            else PreparationRequest(lines[1], lines[2]).takeIf { it.valid() }
        }
    } catch (_: Exception) { null }

    /**
     * Keep the previous status file descriptor open. PrepareStatus atomically
     * renames a fresh record on each update, so its inode cannot be the old
     * still-open one, even if the device clock changed or output was cached.
     */
    fun begin(request: PreparationRequest, old: ModuleStore.InstalledModule?): Attempt {
        val oldStatus = if (statusRecord.isFile) FileInputStream(statusRecord) else null
        try {
            val manifestSha = old?.let { ModuleStore.sha256File(File(it.moduleDir, ModuleStore.MANIFEST_FILE)) }
            record(request)
            return Attempt(request, old?.manifest?.moduleId, manifestSha, oldStatus)
        } catch (error: Exception) {
            oldStatus?.close()
            throw error
        }
    }

    inner class Attempt(val request: PreparationRequest, private val oldId: String?,
                        private val oldManifestSha: String?, private val oldStatus: FileInputStream?) : AutoCloseable {
        val replacement: Boolean get() = oldId != null
        @Volatile var started = false
        @Volatile private var closed = false

        fun freshDone(status: PrepareStatus.Snapshot, cancelled: Boolean): Boolean {
            if (!started || closed || cancelled || status.active || status.code != PhonePreparer.DONE) return false
            return try {
                FileInputStream(statusRecord).use { now ->
                    if (oldStatus == null) true
                    else {
                        val before = Os.fstat(oldStatus.fd)
                        val after = Os.fstat(now.fd)
                        before.st_dev != after.st_dev || before.st_ino != after.st_ino
                    }
                }
            } catch (_: Exception) { false }
        }

        /** In-memory, one exact old module and one current kit. A restarted
         * launcher must ask again rather than silently replacing a game. */
        fun replacementDigest(kit: PrepareKit, ready: ModuleManifest,
                               installed: ModuleStore.InstalledModule?, status: PrepareStatus.Snapshot,
                               cancelled: Boolean): String? {
            if (installed == null || oldId == null || oldManifestSha == null
                || oldId != ready.moduleId || installed.manifest.moduleId != oldId
                || installed.manifest.gameCode != ready.gameCode || !request.matches(kit, ready)
                || !freshDone(status, cancelled)) return null
            return try {
                oldManifestSha.takeIf {
                    ModuleStore.sha256File(File(installed.moduleDir, ModuleStore.MANIFEST_FILE)) == it
                }
            } catch (_: Exception) { null }
        }

        @Synchronized override fun close() {
            if (!closed) {
                closed = true
                try { oldStatus?.close() } catch (_: Exception) { }
            }
        }
    }
}
