package io.github.nassct.ierecomp

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.security.MessageDigest
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** Game-free JVM smoke of the real guard, host store, status file and inode
 * transitions. Android's system calls are simulated by the Linux fixture. */
object MobilePreparationGuardSmoke {
    private const val VERSION = "0.1.0"
    private const val ID = "ie3ogre"
    private const val GAME = "ie3_eur"
    private const val LIB = "libie3_eur.so"
    private val oldBytes = byteArrayOf(127, 69, 76, 70, 1)
    private val newBytes = byteArrayOf(127, 69, 76, 70, 2)

    private fun sha(bytes: ByteArray) = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
    private fun archive(vararg entries: Pair<String, ByteArray>): ByteArray {
        val buffer = ByteArrayOutputStream()
        ZipOutputStream(buffer).use { zip ->
            entries.forEach { (name, data) -> zip.putNextEntry(ZipEntry(name)); zip.write(data); zip.closeEntry() }
        }
        return buffer.toByteArray()
    }
    private fun manifest(lib: ByteArray, code: String = "AXGP", id: String = ID) =
        """{"format_version":1,"abi_version":3,"host_only":true,"engine_version":"$VERSION","sdl_version":"3.4.18","abi":"arm64-v8a","module_id":"$id","game_id":"$GAME","game_code":"$code","region":"EU","languages":["fr"],"title":"Synthetic","library":"$LIB","library_sha256":"${sha(lib)}","pak":"","pak_sha256":"","engine":"3ds","cartridge_sha256":"${"0".repeat(64)}"}"""

    @JvmStatic fun main(args: Array<String>) {
        val files = File(args[0], "files").apply { check(mkdir()) }
        val privateRoot = File(args[0], "no_backup").apply { check(mkdir()) }
        val rawKit = archive("kit.txt" to byteArrayOf(1), "libie_compiler.so" to byteArrayOf(2),
            "libie3_prepare.so" to byteArrayOf(3), "packs/$GAME/pack-id" to sha(byteArrayOf(4)).toByteArray())
        val kit = PrepareKit(files, sha(rawKit))
        kit.install(ByteArrayInputStream(rawKit))
        val store = ModuleStore(files, ModuleManifest.HOST_APP_ID, VERSION, "arm64-v8a", VERSION)
        val old = store.installFromZip(ByteArrayInputStream(archive("module.json" to manifest(oldBytes).toByteArray(), LIB to oldBytes)), false)
        val oldSha = ModuleStore.sha256File(File(old.moduleDir, ModuleStore.MANIFEST_FILE))
        val ready = File(PhonePreparer(files, kit, VERSION, "arm64-v8a", VERSION).workOf(GAME), "module-$ID")
        check(ready.mkdirs())
        File(ready, "module.json").writeText(manifest(newBytes))
        File(ready, LIB).writeBytes(newBytes)
        val prepared = ModuleManifest.readFile(File(ready, "module.json"))
        val status = PrepareStatus(files)
        status.begin().use { it.finish(PhonePreparer.DONE, 1) } // stale completion
        val guard = MobilePreparationGuard(privateRoot, files)
        val request = PreparationRequest(kit.fingerprint(), "AXGP")
        val attempt = guard.begin(request, old)
        check(guard.request() == request)
        attempt.started = true
        check(!attempt.freshDone(status.read(), false))
        check(attempt.replacementDigest(kit, prepared, old, status.read(), false) == null)
        status.begin().use {
            check(!attempt.freshDone(status.read(), false))
            it.finish(PhonePreparer.DONE, 1)
        }
        check(attempt.freshDone(status.read(), false))
        check(!attempt.freshDone(status.read(), true))
        check(attempt.replacementDigest(kit, prepared, old, status.read(), false) == oldSha)
        check(attempt.replacementDigest(kit, prepared, old, status.read(), true) == null)
        val other = ModuleManifest.parse(manifest(newBytes, "AXBP", "ie3bomb"))
        check(attempt.replacementDigest(kit, other, old, status.read(), false) == null)
        val oldManifest = File(old.moduleDir, "module.json")
        val original = oldManifest.readBytes()
        oldManifest.appendText(" ")
        check(attempt.replacementDigest(kit, prepared, old, status.read(), false) == null)
        oldManifest.writeBytes(original)
        // The exact approval is checked once more by the real store under its lease.
        val approved = attempt.replacementDigest(kit, prepared, old, status.read(), false)
        val installed = store.installPrepared(ready, kit, "AXGP", approved)
        check(installed.compatible && store.preparationOriginStatus(ID, kit) == "current")
        check(File(files, "rollback/archive/$ID").isDirectory)
        attempt.close()
        check(!attempt.freshDone(status.read(), false))
        // Recreated plugin can identify the request but no longer has approval.
        check(MobilePreparationGuard(privateRoot, files).request() == request)
        guard.invalidateLocal()
        check(guard.request() == null)
        guard.invalidate()
        check(MobilePreparationGuard(privateRoot, files).request() == null)
        guard.record(request)
        File(privateRoot, "preparation-request").appendText("corrupted")
        check(guard.request() == null)
        println("ok")
    }
}
