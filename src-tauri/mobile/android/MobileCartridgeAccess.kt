package io.github.nassct.ierecomp

import android.app.Activity
import android.net.Uri
import android.os.StatFs
import android.system.Os
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.security.MessageDigest
import java.util.UUID

/** Private copy of a player's selected cartridge for the launcher-only tables,
 * art, editors and randomizer. No backup, sharing, or automatic cloud upload.
 * DS copies are small compared with the preparation kit. A 3DS copy is made
 * only when the player explicitly associates that cartridge for these pages. */
class MobileCartridgeAccess(private val activity: Activity) {
    private val cache = File(activity.noBackupFilesDir, "ie-recomp-cartridges")
    private fun recognised(code: String): Boolean = GameCatalog.lookup(code) != null || ModuleManifest.is3dsGameCode(code)
    private fun file(code: String): File {
        require(recognised(code))
        return File(cache, code + if (ModuleManifest.is3dsGameCode(code)) ".3ds" else ".nds")
    }

    private fun expected3dsHash(code: String): String? = ModuleBridge.openStore(activity).listInstalled()
        .firstOrNull { it.compatible && it.manifest.gameCode == code && it.manifest.is3ds() }?.manifest?.cartridgeSha256

    /** Exact DS edition, or exact raw hash of the installed 3DS module's source. */
    fun linked(code: String): File? {
        if (!recognised(code)) return null
        val source = file(code)
        if (!source.isFile) return null
        if (ModuleManifest.is3dsGameCode(code)) {
            val hash = expected3dsHash(code) ?: return null
            val marker = File(cache, "$code.sha256")
            if (!marker.isFile || marker.length() > 128 || marker.readText().trim() != hash) return null
            return source
        }
        return try {
            val head = FileInputStream(source).use { PrepareKit.readHead(it) }
            source.takeIf { PrepareKit.kindOf(head) == PrepareKit.Kind.CARTRIDGE && String(head, 0x0C, 4, Charsets.ISO_8859_1) == code }
        } catch (_: Exception) { null }
    }

    fun all(): List<Pair<String, File>> {
        val codes = cache.listFiles()?.map { it.name.substringBefore('.') }?.distinct().orEmpty()
        return codes.mapNotNull { code -> linked(code)?.let { code to it } }
    }

    fun associate(uri: Uri, code: String, cancelled: () -> Boolean = { false }): File {
        require(recognised(code) && uri.scheme == "content")
        val n3ds = ModuleManifest.is3dsGameCode(code)
        val expected = if (n3ds) expected3dsHash(code) ?: throw java.io.IOException("No matching 3DS module") else null
        val maxSize = if (n3ds) 4L * 1024 * 1024 * 1024 else 512L * 1024 * 1024
        if (!cache.isDirectory && !cache.mkdirs()) throw java.io.IOException("Cannot create private cartridge folder")
        val destination = file(code)
        val scratch = File(cache, ".$code-${UUID.randomUUID()}.part")
        val digest = MessageDigest.getInstance("SHA-256")
        try {
            activity.contentResolver.openFileDescriptor(uri, "r")?.use { descriptor ->
                Os.lseek(descriptor.fileDescriptor, 0, android.system.OsConstants.SEEK_SET)
                val size = descriptor.statSize
                if (size <= 0 || size > maxSize || StatFs(cache.absolutePath).availableBytes < size + 8L * 1024 * 1024) {
                    throw java.io.IOException("Cartridge needs local free space")
                }
                // The system descriptor belongs to this scope only; the copy
                // lives in the app's no-backup directory, never in the player's files.
                android.os.ParcelFileDescriptor.AutoCloseInputStream(android.os.ParcelFileDescriptor.dup(descriptor.fileDescriptor)).use { input ->
                    FileOutputStream(scratch).use { output ->
                        val head = PrepareKit.readHead(input)
                        if (!n3ds && (PrepareKit.kindOf(head) != PrepareKit.Kind.CARTRIDGE || String(head, 0x0C, 4, Charsets.ISO_8859_1) != code)) {
                            throw IllegalArgumentException("Wrong cartridge edition")
                        }
                        output.write(head)
                        digest.update(head)
                        var total = head.size.toLong()
                        val buffer = ByteArray(256 * 1024)
                        while (true) {
                            if (cancelled()) throw java.io.IOException("Cartridge association cancelled")
                            val count = input.read(buffer)
                            if (count < 0) break
                            if (count == 0) continue
                            total += count
                            if (total > size || total > maxSize) throw java.io.IOException("Cartridge exceeds its declared size")
                            digest.update(buffer, 0, count)
                            output.write(buffer, 0, count)
                        }
                        if (total != size) throw java.io.IOException("Incomplete cartridge")
                        output.fd.sync()
                    }
                }
            } ?: throw java.io.IOException("Cannot open cartridge")
            val hash = digest.digest().joinToString("") { "%02x".format(it) }
            if (expected != null && !expected.equals(hash, true)) throw IllegalArgumentException("Cartridge does not match prepared module")
            // Atomically replace only the disposable local cache, never the
            // original cartridge. In-game saves are in a completely separate tree.
            Os.rename(scratch.absolutePath, destination.absolutePath)
            if (n3ds) {
                val marker = File(cache, "$code.sha256")
                val staged = File(cache, ".$code-${UUID.randomUUID()}.sha.part")
                try {
                    staged.writeText(hash)
                    Os.rename(staged.absolutePath, marker.absolutePath)
                } finally { staged.delete() }
            }
            return destination
        } finally { scratch.delete() }
    }
}
