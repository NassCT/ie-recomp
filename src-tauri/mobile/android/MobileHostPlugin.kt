package io.github.nassct.ierecomp

import android.app.Activity
import android.app.AlertDialog
import android.view.WindowManager
import android.content.Intent
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.provider.Settings
import androidx.core.content.FileProvider
import android.net.Uri
import android.os.Build
import android.os.SystemClock
import android.provider.OpenableColumns
import java.io.File
import java.util.UUID
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Channel
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class LaunchGameArgs {
    lateinit var gameCode: String
    var diagnostic: Boolean = false
}

@InvokeArg
class PrepareArgs {
    lateinit var cartridge: String
    var expected: String? = null
    // Set only by the explicit warning/confirmation path, for one edition.
    var reprepareCode: String? = null
}

@InvokeArg
class DocumentGrantArgs {
    lateinit var uri: String
    var write: Boolean = false
}

@InvokeArg
class ReadDocumentArgs {
    lateinit var uri: String
    var maxBytes: Long = 0
}

@InvokeArg
class WriteDocumentArgs {
    lateinit var uri: String
    lateinit var source: String
    var maxBytes: Long = 0
}

@InvokeArg
class InstallUpdateArgs {
    lateinit var path: String
    lateinit var version: String
}

@InvokeArg
class TransferArgs {
    lateinit var progress: Channel
}

@InvokeArg
class OpenLinkArgs { lateinit var url: String }

@InvokeArg
class OpenAccountLinkArgs { lateinit var base: String; lateinit var url: String }

@InvokeArg
class ClipboardArgs { lateinit var text: String }

@InvokeArg
class ShareShotArgs {
    lateinit var path: String
    lateinit var moduleId: String
    var modified: Long = -1
}

@InvokeArg
class PreparationNoticeArgs { lateinit var id: String }

/** Native game module inventory for the shared launcher. Does not fabricate installed games. */
@TauriPlugin
class MobileHostPlugin(private val activity: Activity) : Plugin(activity) {
    private val worker = Executors.newSingleThreadExecutor()
    private val cartridgeAccess = MobileCartridgeAccess(activity)
    private val preparing = AtomicBoolean(false)
    private val cancelled = AtomicBoolean(false)
    private val transferBusy = AtomicBoolean(false)
    private val transferCancelled = AtomicBoolean(false)
    @Volatile private var activePc: PcLink? = null
    @Volatile private var startingUntil = 0L
    private var pendingCartridge: Uri? = null
    private val preparationGuard = MobilePreparationGuard(activity.noBackupFilesDir, activity.filesDir)
    @Volatile private var preparationAttempt: MobilePreparationGuard.Attempt? = null
    private var committedPreparation: String? = null

    @Command
    fun prepareGame(invoke: Invoke) {
        if (!preparing.compareAndSet(false, true)) {
            invoke.reject("prepare.alreadyRunning")
            return
        }
        cancelled.set(false)
        worker.execute {
            try {
                val args = invoke.parseArgs(PrepareArgs::class.java)
                val uri = Uri.parse(args.cartridge)
                require(uri.scheme == "content" || uri.scheme == "file")
                val head = activity.contentResolver.openInputStream(uri)?.use { PrepareKit.readHead(it) }
                    ?: throw IllegalArgumentException("prepare.cartridgeMissing")
                if (PrepareKit.kindOf(head) != PrepareKit.Kind.CARTRIDGE) {
                    throw IllegalArgumentException("prepare.noGameKit")
                }
                val code = activity.contentResolver.openInputStream(uri)?.use { PrepareKit.codeOf(it) }
                    ?: throw IllegalArgumentException("prepare.noGameKit")
                require(GameCatalog.lookup(code) != null || ModuleManifest.is3dsGameCode(code)) { "prepare.noGameKit" }
                require(args.expected == null || args.expected == code) {
                    if (args.reprepareCode != null) "prepare.wrongReprepareEdition" else "prepare.cartridgeReadFailed"
                }
                if (GameSession.running(activity.filesDir)) throw IllegalStateException("prepare.closeGame")
                if (PrepareStatus(activity.filesDir).read().active) throw IllegalStateException("prepare.alreadyRunning")
                val store = ModuleBridge.openStore(activity)
                store.recoverPendingReplacements()
                checkedReplacement(args, code, store)
                val kit = ModuleBridge.openKit(activity)
                if (!kit.isInstalled || (ModuleManifest.is3dsGameCode(code) && !kit.has3ds())) {
                    if (BuildConfig.EMBEDDED_PREPARATION_KIT) {
                        // A private preview can carry the exact game-free kit.
                        // It is installed only after the actual cartridge is known.
                        activity.assets.open("preparation.iekit").use { kit.install(it) }
                    } else if (KitDownload.validRelease(BuildConfig.KIT_URL)) {
                        KitDownload.install(BuildConfig.KIT_URL, kit, object : KitDownload.Progress {
                            override fun received(bytes: Long, total: Long) {
                                if (cancelled.get()) throw java.io.IOException("prepare.cancelled")
                            }
                        })
                    } else {
                        // Private previews have no published kit URL. Let the player
                        // import their pinned kit once, then resume the same cartridge.
                        pendingCartridge = uri
                        activity.runOnUiThread {
                            startActivityForResult(invoke, Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                                addCategory(Intent.CATEGORY_OPENABLE)
                                type = "*/*"
                            }, "kitChosen")
                        }
                        return@execute
                    }
                }
                startCompiler(invoke, uri, code, head)
            } catch (ex: Exception) { abortPreparation(invoke, ex.message) }
        }
    }

    @ActivityCallback
    fun kitChosen(invoke: Invoke, result: ActivityResult) {
        val cartridge = pendingCartridge
        pendingCartridge = null
        if (result.resultCode != Activity.RESULT_OK || result.data?.data == null || cartridge == null || cancelled.get()) {
            abortPreparation(invoke, "prepare.cancelled")
            return
        }
        worker.execute {
            try {
                activity.contentResolver.openInputStream(result.data!!.data!!)?.use { ModuleBridge.openKit(activity).install(it) }
                    ?: throw IllegalArgumentException("prepare.noKit")
                val head = activity.contentResolver.openInputStream(cartridge)?.use { PrepareKit.readHead(it) }
                    ?: throw IllegalArgumentException("prepare.cartridgeMissing")
                val code = activity.contentResolver.openInputStream(cartridge)?.use { PrepareKit.codeOf(it) }
                    ?: throw IllegalArgumentException("prepare.noGameKit")
                val args = invoke.parseArgs(PrepareArgs::class.java)
                require(args.expected == null || args.expected == code) {
                    if (args.reprepareCode != null) "prepare.wrongReprepareEdition" else "prepare.cartridgeReadFailed"
                }
                startCompiler(invoke, cartridge, code, head)
            } catch (ex: Exception) { abortPreparation(invoke, ex.message) }
        }
    }

    private fun abortPreparation(invoke: Invoke, error: String?) {
        preparing.set(false)
        startingUntil = 0
        val safe = error?.takeIf { it.startsWith("prepare.") && it.matches(Regex("prepare\\.[a-zA-Z]+")) }
        invoke.reject(safe ?: "prepare.extractFailed")
    }

    private fun checkedReplacement(args: PrepareArgs, code: String, store: ModuleStore): ModuleStore.InstalledModule? {
        val old = store.listInstalled().firstOrNull { it.manifest.gameCode == code }
        if (old != null) {
            require(args.expected == code && args.reprepareCode == code) { "prepare.reprepareRequired" }
        } else {
            // A confirmation for a disappeared/changed edition isn't permission
            // to install some other edition.
            require(args.reprepareCode == null) { "prepare.reprepareRequired" }
        }
        return old
    }

    private fun startCompiler(invoke: Invoke, uri: Uri, code: String, head: ByteArray) {
        val kit = ModuleBridge.openKit(activity)
        val game = kit.gameOf(head) ?: throw IllegalArgumentException("prepare.noGameKit")
        if (GameSession.running(activity.filesDir)) throw IllegalStateException("prepare.closeGame")
        if (PrepareStatus(activity.filesDir).read().active) throw IllegalStateException("prepare.alreadyRunning")
        val store = ModuleBridge.openStore(activity)
        store.recoverPendingReplacements()
        val old = checkedReplacement(invoke.parseArgs(PrepareArgs::class.java), code, store)
        // Do not change the existing edition's editor cache on a replacement
        // before the compiler has verified the full selected cartridge.
        if (old == null && !ModuleManifest.is3dsGameCode(code)) {
            try { cartridgeAccess.associate(uri, code) { cancelled.get() } } catch (_: Exception) { }
        }
        val attempt = preparationGuard.begin(PreparationRequest(kit.fingerprint(), code), old)
        preparationAttempt?.close()
        preparationAttempt = attempt
        committedPreparation = null
        activity.runOnUiThread {
            try {
                if (cancelled.get()) throw IllegalStateException("prepare.cancelled")
                startingUntil = SystemClock.elapsedRealtime() + 10_000
                ModuleBridge.startPreparing(activity, game, uri)
                attempt.started = true
                preparing.set(false)
                invoke.resolve(JSObject().apply { put("gameCode", code) })
                if (Build.VERSION.SDK_INT >= 33) {
                    activity.requestPermissions(arrayOf("android.permission.POST_NOTIFICATIONS"), 23)
                }
            } catch (ex: Exception) {
                attempt.close()
                if (preparationAttempt === attempt) preparationAttempt = null
                preparationGuard.invalidateLocal()
                worker.execute { try { preparationGuard.invalidate() } catch (_: Exception) { } }
                abortPreparation(invoke, ex.message)
            }
        }
    }

    /** Consume only exact edition output from the current authenticated kit.
     * Recover first-time preparation after activity recreation; a replacement
     * needs fresh DONE and the live, explicitly confirmed attempt. */
    private fun commitReadyModule(store: ModuleStore, status: PrepareStatus.Snapshot): String? {
        if (cancelled.get() || status.active || status.code != PhonePreparer.DONE || preparing.get()
            || SystemClock.elapsedRealtime() < startingUntil || GameSession.running(activity.filesDir)) return null
        store.recoverPendingReplacements()
        val kit = ModuleBridge.openKit(activity)
        val request = preparationGuard.request() ?: return null
        if (!kit.isInstalled || request.kitSha != kit.fingerprint()) return null
        val attempt = preparationAttempt
        if (attempt != null && !attempt.freshDone(status, cancelled.get())) return "prepare.mobileInterrupted"
        // Never install another edition just because it has a ready directory.
        val ready = ModuleBridge.openPreparer(activity).readyModules().mapNotNull { module ->
            try {
                val manifest = ModuleManifest.readFile(File(module, ModuleStore.MANIFEST_FILE))
                if (request.matches(kit, manifest)) module to manifest else null
            } catch (_: Exception) { null }
        }
        if (ready.isEmpty()) return if (attempt != null && committedPreparation != request.code) "prepare.mobileInterrupted" else null
        if (ready.size != 1) return "prepare.mobileInterrupted"
        val (module, manifest) = ready.single()
        // Check the actual target folder too, including a corrupted manifest
        // that listInstalled() deliberately skips. No silent replacement.
        val target = File(store.modulesRoot, manifest.moduleId)
        val priorDigest = if (target.exists()) {
            val installed = store.listInstalled().firstOrNull {
                it.manifest.moduleId == manifest.moduleId && it.manifest.gameCode == request.code
            }
            attempt?.replacementDigest(kit, manifest, installed, status, cancelled.get())
                ?: return "prepare.reprepareConfirmAgain"
        } else {
            if (attempt != null && attempt.replacement) return "prepare.reprepareConfirmAgain"
            null
        }
        return try {
            // The native store repeats exact code and prior-manifest checks
            // under the game-session lease; another import cannot race this.
            val installed = store.installPrepared(module, kit, request.code, priorDigest)
            if (installed.manifest.gameCode != request.code || !installed.compatible)
                throw java.io.IOException("Unexpected prepared module")
            committedPreparation = installed.manifest.gameCode
            attempt?.close()
            preparationAttempt = null
            null
        } catch (error: Exception) {
            error.message?.takeIf { it == "prepare.reprepareRequired" || it == "prepare.reprepareConfirmAgain" }
                ?: "prepare.mobileInstallFailed"
        }
    }

    @Command
    fun preparationStatus(invoke: Invoke) {
        worker.execute {
            try {
                val status = PrepareStatus(activity.filesDir).read()
                if (status.active) startingUntil = 0
                val running = status.active || preparing.get() || SystemClock.elapsedRealtime() < startingUntil
                var commitError: String? = null
                if (!running && !GameSession.running(activity.filesDir)) {
                    val store = ModuleBridge.openStore(activity)
                    store.recoverPendingReplacements()
                    if (status.code == PhonePreparer.DONE) commitError = commitReadyModule(store, status)
                    else {
                        preparationAttempt?.close()
                        preparationAttempt = null
                    }
                }
                invoke.resolve(JSObject().apply {
                    put("running", running)
                    put("code", if (commitError != null) PhonePreparer.FAILED else status.code)
                    // Legacy percentage remains for older adapters only. Stage
                    // and optional denominator are actual live native reports.
                    put("percent", if (status.active || !running) status.percent else 0)
                    put("stage", if (status.active && PrepareStatus.validStage(status.stage)) status.stage else org.json.JSONObject.NULL)
                    val measured = status.compile
                    put("compileMeasurement", if (status.active && status.stage == PrepareStatus.STAGE_COMPILE && measured != null)
                        JSObject().apply {
                            put("attempt", measured.attempt)
                            put("completed", measured.completed)
                            put("total", measured.total)
                            put("reused", measured.reused)
                            put("sourceBytesDone", measured.sourceBytesDone)
                            put("sourceBytesTotal", measured.sourceBytesTotal)
                            put("cacheVerified", measured.cacheVerified)
                        } else org.json.JSONObject.NULL)
                    // Don't show the previous job's terminal time during
                    // the service startup grace for a new job.
                    put("nativeElapsedMs", if (status.elapsedMs >= 0 && (status.active || !running)) status.elapsedMs else org.json.JSONObject.NULL)
                    put("batteryLow", running && PrepareService.batteryLow(activity))
                    put("committedCode", committedPreparation ?: org.json.JSONObject.NULL)
                    put("commitError", commitError ?: org.json.JSONObject.NULL)
                })
            } catch (ex: Exception) { invoke.reject("prepare.replaceFailed") }
        }
    }

    @Command
    fun cancelPreparation(invoke: Invoke) {
        cancelled.set(true)
        preparationAttempt?.close()
        preparationGuard.invalidateLocal()
        worker.execute { try { preparationGuard.invalidate() } catch (_: Exception) { } }
        activity.runOnUiThread {
            try {
                if (PrepareStatus(activity.filesDir).read().active || SystemClock.elapsedRealtime() < startingUntil) {
                    ModuleBridge.stopPreparing(activity)
                }
                startingUntil = 0
                invoke.resolve()
            } catch (ex: Exception) { invoke.reject("prepare.crashed") }
        }
    }

    private fun config(invoke: Invoke): GameLaunchConfig {
        val code = invoke.parseArgs(LaunchGameArgs::class.java).gameCode
        val store = ModuleBridge.openStore(activity)
        val module = store.listInstalled().firstOrNull { it.compatible && it.manifest.gameCode == code }
            ?: throw IllegalArgumentException("The selected module is not installed")
        return store.prepareLaunch(module.manifest.moduleId)
    }

    private fun documentRoot(): File = File(activity.cacheDir.canonicalFile, "ie-recomp-documents").apply {
        if (!isDirectory && !mkdir()) throw java.io.IOException("Cannot create document cache")
        if (canonicalFile != absoluteFile || !isDirectory) throw java.io.IOException("Invalid document cache")
    }

    /** The chooser grants an exact content URI. A raw path, a file URI, or
     * an exported provider's ambient permission alone is not consent. */
    private fun grantedDocument(raw: String, mode: Int): Uri? {
        return try {
            if (!raw.startsWith("content://") || raw.length > 32 * 1024 ||
                raw.any { it.isISOControl() || it.isWhitespace() || it == '\\' || it == '#' }) return null
            val uri = Uri.parse(raw)
            val authority = uri.encodedAuthority ?: return null
            if (uri.scheme != "content" || !uri.isHierarchical || uri.fragment != null ||
                uri.encodedPath.isNullOrEmpty() ||
                !authority.matches(Regex("(?:[0-9]{1,10}@)?[A-Za-z0-9._-]{1,255}"))) return null
            if (activity.checkUriPermission(uri, android.os.Process.myPid(), android.os.Process.myUid(), mode)
                != PackageManager.PERMISSION_GRANTED) return null
            uri
        } catch (_: Exception) { null }
    }

    @Command
    fun checkDocument(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(DocumentGrantArgs::class.java)
            val flag = if (args.write) Intent.FLAG_GRANT_WRITE_URI_PERMISSION else Intent.FLAG_GRANT_READ_URI_PERMISSION
            if (grantedDocument(args.uri, flag) == null) invoke.reject("android.documentRequired")
            else invoke.resolve()
        } catch (_: Exception) { invoke.reject("android.documentRequired") }
    }

    private fun documentName(uri: Uri): String {
        val name = activity.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) cursor.getString(0) else null
        } ?: throw IllegalArgumentException("Document has no name")
        if (name.length !in 1..240 || name == "." || name == ".." || name.any { it == '/' || it == '\\' || it.isISOControl() }) {
            throw IllegalArgumentException("Invalid document name")
        }
        return name
    }

    private fun copyBounded(input: java.io.InputStream, output: java.io.OutputStream, limit: Long) {
        require(limit in 1..(2L * 1024 * 1024 * 1024))
        val buffer = ByteArray(64 * 1024)
        var total = 0L
        while (true) {
            val count = input.read(buffer)
            if (count < 0) break
            if (count == 0) continue
            total += count
            if (total > limit) throw java.io.IOException("Document exceeds its size limit")
            output.write(buffer, 0, count)
        }
    }

    @Command
    fun readDocument(invoke: Invoke) {
        worker.execute {
            var folder: File? = null
            var destination: File? = null
            try {
                val args = invoke.parseArgs(ReadDocumentArgs::class.java)
                val uri = grantedDocument(args.uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
                if (uri == null) { invoke.reject("android.documentRequired"); return@execute }
                require(args.maxBytes in 1..(2L * 1024 * 1024 * 1024))
                val name = documentName(uri)
                val dir = File(documentRoot(), UUID.randomUUID().toString())
                folder = dir
                if (!dir.mkdir()) throw java.io.IOException("Cannot stage document")
                val file = File(dir, name)
                destination = file
                activity.contentResolver.openInputStream(uri)?.use { input ->
                    file.outputStream().use { output -> copyBounded(input, output, args.maxBytes) }
                } ?: throw java.io.IOException("Cannot read selected document")
                invoke.resolve(JSObject().apply { put("path", file.absolutePath) })
            } catch (ex: Exception) {
                destination?.delete()
                folder?.delete()
                invoke.reject("Cannot read selected document")
            }
        }
    }

    @Command
    fun writeDocument(invoke: Invoke) {
        worker.execute {
            try {
                val args = invoke.parseArgs(WriteDocumentArgs::class.java)
                val uri = grantedDocument(args.uri, Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
                if (uri == null) { invoke.reject("android.documentRequired"); return@execute }
                require(args.maxBytes in 1..(2L * 1024 * 1024 * 1024))
                val file = File(args.source).absoluteFile
                require(file.canonicalFile == file && file.parentFile?.parentFile == documentRoot().canonicalFile &&
                    file.isFile && file.length() <= args.maxBytes)
                // The system picker grants this specific destination; never write
                // a path supplied by a provider or the name of the original save.
                activity.contentResolver.openOutputStream(uri, "wt")?.use { output ->
                    file.inputStream().use { input -> copyBounded(input, output, args.maxBytes) }
                } ?: throw java.io.IOException("Cannot write selected document")
                invoke.resolve()
            } catch (ex: Exception) { invoke.reject("Cannot write selected document") }
        }
    }

    @Suppress("DEPRECATION")
    private fun signingFlags(): Int = if (Build.VERSION.SDK_INT >= 28) PackageManager.GET_SIGNING_CERTIFICATES else PackageManager.GET_SIGNATURES

    @Suppress("DEPRECATION")
    private fun signingCertificates(info: PackageInfo): Set<String> {
        val signers = if (Build.VERSION.SDK_INT >= 28) info.signingInfo?.apkContentsSigners else info.signatures
        return signers.orEmpty().map { signature ->
            java.security.MessageDigest.getInstance("SHA-256").digest(signature.toByteArray()).joinToString("") { "%02x".format(it) }
        }.toSet()
    }

    @Suppress("DEPRECATION")
    private fun versionCode(info: PackageInfo): Long = if (Build.VERSION.SDK_INT >= 28) info.longVersionCode else info.versionCode.toLong()

    private fun updateFile(invoke: Invoke): File {
        val args = invoke.parseArgs(InstallUpdateArgs::class.java)
        // Private previews deliberately do not consume public release APKs.
        require(activity.packageName == ModuleBridge.HOST_APP_ID)
        val file = File(args.path).canonicalFile
        val updates = File(activity.cacheDir, "ie-recomp-updates").canonicalFile
        require(file.parentFile == updates && file.name.endsWith(".apk") && file.isFile)
        val pm = activity.packageManager
        val installed = pm.getPackageInfo(activity.packageName, signingFlags())
        val candidate = pm.getPackageArchiveInfo(file.absolutePath, signingFlags())
            ?: throw IllegalArgumentException("Invalid Android package")
        val trusted = signingCertificates(installed)
        require(candidate.packageName == installed.packageName && candidate.versionName == args.version &&
            versionCode(candidate) > versionCode(installed) && trusted.isNotEmpty() && signingCertificates(candidate) == trusted)
        return file
    }

    @Command
    fun installUpdate(invoke: Invoke) {
        worker.execute {
            try {
                updateFile(invoke)
                if (GameSession.running(activity.filesDir) || PrepareStatus(activity.filesDir).read().active) {
                    invoke.reject("updates.closeGame")
                    return@execute
                }
                activity.runOnUiThread {
                    try {
                        if (Build.VERSION.SDK_INT >= 26 && !activity.packageManager.canRequestPackageInstalls()) {
                            startActivityForResult(invoke, Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                                Uri.parse("package:" + activity.packageName)), "updatePermission")
                        } else openInstaller(invoke)
                    } catch (_: Exception) { invoke.reject("updates.installerFailed") }
                }
            } catch (_: Exception) { invoke.reject("updates.installerFailed") }
        }
    }

    @ActivityCallback
    fun updatePermission(invoke: Invoke, result: ActivityResult) {
        if (Build.VERSION.SDK_INT >= 26 && !activity.packageManager.canRequestPackageInstalls()) {
            invoke.reject("updates.installerFailed")
        } else openInstaller(invoke)
    }

    @Suppress("DEPRECATION")
    private fun openInstaller(invoke: Invoke) {
        worker.execute {
            try {
                val file = updateFile(invoke)
                if (GameSession.running(activity.filesDir) || PrepareStatus(activity.filesDir).read().active) {
                    invoke.reject("updates.closeGame")
                    return@execute
                }
                val uri = FileProvider.getUriForFile(activity, activity.packageName + ".updates", file)
                // Android's own package installer always asks the player to confirm
                // (including updates), and protects the existing application data.
                activity.runOnUiThread {
                    try {
                        startActivityForResult(invoke, Intent(Intent.ACTION_INSTALL_PACKAGE).apply {
                            setDataAndType(uri, "application/vnd.android.package-archive")
                            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                            putExtra(Intent.EXTRA_RETURN_RESULT, true)
                        }, "updateFinished")
                    } catch (_: Exception) { invoke.reject("updates.installerFailed") }
                }
            } catch (_: Exception) { invoke.reject("updates.installerFailed") }
        }
    }

    @ActivityCallback
    fun updateFinished(invoke: Invoke, result: ActivityResult) {
        // A successful installation usually replaces this process. If it does
        // return here, verify the installed version, not just the intent result.
        try {
            val expected = invoke.parseArgs(InstallUpdateArgs::class.java).version
            val installed = activity.packageManager.getPackageInfo(activity.packageName, 0)
            if (result.resultCode == Activity.RESULT_OK && installed.versionName == expected) invoke.resolve()
            else invoke.reject("updates.interrupted")
        } catch (ex: Exception) { invoke.reject("updates.installerFailed") }
    }

    private fun beginTransfer(invoke: Invoke, scan: Boolean) {
        if (!transferBusy.compareAndSet(false, true)) { invoke.reject("android.alreadyRunning"); return }
        transferCancelled.set(false)
        activity.runOnUiThread {
            try {
                if (GameSession.running(activity.filesDir) || PrepareStatus(activity.filesDir).read().active) {
                    throw IllegalStateException("prepare.closeGame")
                }
                val intent = if (scan) Intent(activity, ScanActivity::class.java) else Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = "*/*"
                }
                startActivityForResult(invoke, intent, if (scan) "pcCodeChosen" else "moduleChosen")
            } catch (ex: Exception) { finishTransfer(invoke, emptyList(), listOf(activity.getString(R.string.prepare_busy))) }
        }
    }

    @Command
    fun scanPc(invoke: Invoke) = beginTransfer(invoke, true)

    @Command
    fun importModule(invoke: Invoke) = beginTransfer(invoke, false)

    @Command
    fun cancelTransfer(invoke: Invoke) {
        transferCancelled.set(true)
        // Disconnect the active TLS request on its own thread; the serial
        // worker may be inside a socket read and cannot handle cancellation.
        val pc = activePc
        if (pc != null) Thread { pc.cancel() }.start()
        invoke.resolve()
    }

    private fun transferProgress(invoke: Invoke, phase: String, game: String = "", fraction: Int = 0) {
        try {
            invoke.parseArgs(TransferArgs::class.java).progress.send(JSObject().apply {
                put("phase", phase)
                put("gameCode", game)
                put("percent", fraction.coerceIn(0, 100))
            })
        } catch (_: Exception) { }
    }

    private fun finishTransfer(invoke: Invoke, installed: List<String>, errors: List<String>, cancelled: Boolean = transferCancelled.get()) {
        transferBusy.set(false)
        activePc = null
        activity.runOnUiThread {
            activity.window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            invoke.resolve(JSObject().apply {
                put("installed", JSArray(installed))
                put("errors", JSArray(errors))
                put("cancelled", cancelled)
            })
        }
    }

    private fun askSigner(invoke: Invoke, signer: String, onApproved: () -> Unit) {
        activity.runOnUiThread {
            if (transferCancelled.get()) { finishTransfer(invoke, emptyList(), emptyList(), true); return@runOnUiThread }
            AlertDialog.Builder(activity)
                .setTitle(R.string.trust_signer_title)
                .setMessage(activity.getString(R.string.trust_signer_message, GameCatalog.formatFingerprintReadable(signer)))
                .setPositiveButton(R.string.trust_action) { _, _ -> onApproved() }
                .setNegativeButton(R.string.cancel_action) { _, _ -> finishTransfer(invoke, emptyList(), emptyList(), true) }
                .setOnCancelListener { finishTransfer(invoke, emptyList(), emptyList(), true) }
                .show()
        }
    }

    @ActivityCallback
    fun moduleChosen(invoke: Invoke, result: ActivityResult) {
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null || transferCancelled.get()) {
            finishTransfer(invoke, emptyList(), emptyList(), true)
        } else importModuleUri(invoke, uri, null)
    }

    private fun importModuleUri(invoke: Invoke, uri: Uri, approved: String?) {
        worker.execute {
            try {
                require(!GameSession.running(activity.filesDir) && !PrepareStatus(activity.filesDir).read().active)
                require(!transferCancelled.get())
                transferProgress(invoke, "install")
                val store = ModuleBridge.openStore(activity)
                val installed = activity.contentResolver.openInputStream(uri)?.use { input ->
                    store.installFromZipMatching(object : java.io.FilterInputStream(input) {
                        override fun read(): Int { if (transferCancelled.get()) throw java.io.IOException("cancelled"); return super.read() }
                        override fun read(b: ByteArray, off: Int, len: Int): Int { if (transferCancelled.get()) throw java.io.IOException("cancelled"); return super.read(b, off, len) }
                    }, approved != null, null, null, approved)
                } ?: throw java.io.IOException("Cannot open selected module")
                finishTransfer(invoke, listOf(installed.manifest.gameCode), emptyList())
            } catch (ex: ModuleStore.UntrustedSignerException) {
                askSigner(invoke, ex.fingerprint) { importModuleUri(invoke, uri, ex.fingerprint) }
            } catch (ex: Exception) {
                finishTransfer(invoke, emptyList(), if (transferCancelled.get()) emptyList() else listOf(transferError(ex)))
            }
        }
    }

    @ActivityCallback
    fun pcCodeChosen(invoke: Invoke, result: ActivityResult) {
        val code = result.data?.getStringExtra(ScanActivity.EXTRA_CODE)
        val problem = result.data?.getStringExtra(ScanActivity.EXTRA_PROBLEM)
        if (problem != null) {
            finishTransfer(invoke, emptyList(), listOf(activity.getString(if (problem == ScanActivity.NO_PERMISSION) R.string.err_camera_refused else R.string.err_no_camera)))
        } else if (result.resultCode != Activity.RESULT_OK || code.isNullOrEmpty() || transferCancelled.get()) {
            finishTransfer(invoke, emptyList(), emptyList(), true)
        } else {
            activity.window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            worker.execute {
                try {
                    transferProgress(invoke, "connect")
                    val pc = PcLink.parse(code)
                    activePc = pc
                    if (transferCancelled.get()) pc.cancel()
                    val items = pc.list()
                    val store = ModuleBridge.openStore(activity)
                    val signers = items.map { it.signer }.filter { it.isNotEmpty() && !store.trustedSigners.contains(it) }.distinct()
                    // The QR authenticates the link; an unfamiliar signing key
                    // still gets a real confirmation before any module is altered.
                    confirmPcSigners(invoke, pc, items, signers, 0)
                } catch (_: PcLink.BadCodeException) {
                    finishTransfer(invoke, emptyList(), listOf(activity.getString(R.string.err_pc_bad_code)))
                } catch (ex: Exception) {
                    finishTransfer(invoke, emptyList(), if (transferCancelled.get()) emptyList() else listOf(transferError(ex)))
                }
            }
        }
    }

    private fun transferError(error: Throwable): String {
        return when (error) {
            is PcLink.BadCodeException -> activity.getString(R.string.err_pc_bad_code)
            is PcLink.RefusedException -> activity.getString(R.string.err_pc_refused)
            is PcLink.UnreachableException -> activity.getString(R.string.err_pc_unreachable)
            is PcLink.LostException -> activity.getString(R.string.err_pc_lost)
            else -> {
                val detail = ModuleError.classify(error)
                when (detail.code) {
                    ModuleError.Code.CANNOT_OPEN_FILE -> activity.getString(R.string.err_cannot_open_file)
                    ModuleError.Code.INVALID_ARCHIVE -> activity.getString(R.string.err_invalid_archive)
                    ModuleError.Code.MISSING_MANIFEST -> activity.getString(R.string.err_missing_manifest)
                    ModuleError.Code.INVALID_MANIFEST -> activity.getString(R.string.err_invalid_manifest)
                    ModuleError.Code.UNSUPPORTED_FORMAT -> activity.getString(R.string.err_unsupported_format)
                    ModuleError.Code.NOT_HOST_ONLY -> activity.getString(R.string.err_not_host_only)
                    ModuleError.Code.ENGINE_MISMATCH -> activity.getString(R.string.err_engine_mismatch, detail.arg1, detail.arg2)
                    ModuleError.Code.ABI_MISMATCH -> activity.getString(R.string.err_abi_mismatch, detail.arg1, detail.arg2)
                    ModuleError.Code.UNSAFE_ARCHIVE -> activity.getString(R.string.err_unsafe_archive)
                    ModuleError.Code.ARCHIVE_TOO_LARGE -> activity.getString(R.string.err_archive_too_large)
                    ModuleError.Code.INTEGRITY_MISMATCH -> activity.getString(R.string.err_integrity_mismatch)
                    ModuleError.Code.INVALID_BINARY -> activity.getString(R.string.err_invalid_binary)
                    else -> activity.getString(R.string.err_storage_io)
                }
            }
        }
    }

    private fun confirmPcSigners(invoke: Invoke, pc: PcLink, items: List<PcLink.Item>, signers: List<String>, index: Int) {
        if (transferCancelled.get()) { finishTransfer(invoke, emptyList(), emptyList(), true); return }
        if (index < signers.size) {
            askSigner(invoke, signers[index]) { confirmPcSigners(invoke, pc, items, signers, index + 1) }
            return
        }
        worker.execute {
            val installed = mutableListOf<String>()
            val errors = mutableListOf<String>()
            try {
                val store = ModuleBridge.openStore(activity)
                for (item in items) {
                    if (transferCancelled.get()) break
                    if (GameSession.running(activity.filesDir) || PrepareStatus(activity.filesDir).read().active) throw IllegalStateException("busy")
                    val expected = ModuleBridge.engineVersionForGameCode(item.gameCode)
                    if (expected.isEmpty() || expected != item.engineVersion) {
                        errors.add(activity.getString(R.string.err_pc_version, item.title, item.engineVersion, expected.ifEmpty { "3DS" }))
                        continue
                    }
                    try {
                        var last = -1
                        pc.download(item, PcLink.Progress { received, size ->
                            if (transferCancelled.get()) throw java.io.IOException("cancelled")
                            val percent = if (size > 0) (received * 100 / size).coerceIn(0, 100).toInt() else 0
                            if (percent != last) { last = percent; transferProgress(invoke, "download", item.gameCode, percent) }
                        }).use { input ->
                            store.installFromZipMatching(input, true, item.gameCode, item.engineVersion, item.signer)
                        }
                        installed.add(item.gameCode)
                        try { pc.installed(item) } catch (_: java.io.IOException) { /* module is installed */ }
                    } catch (ex: PcLink.LostException) { throw ex }
                      catch (ex: PcLink.RefusedException) { throw ex }
                      catch (ex: Exception) {
                        if (transferCancelled.get()) break
                        // A damaged module or a full disk is not a Wi-Fi error;
                        // preserve installed modules and try the other offers.
                        errors.add(item.title + ": " + transferError(ex))
                    }
                }
            } catch (ex: Exception) {
                if (!transferCancelled.get()) errors.add(transferError(ex))
            }
            finishTransfer(invoke, installed, errors)
        }
    }

    @Command
    fun linkCartridge(invoke: Invoke) {
        activity.runOnUiThread {
            try {
                val code = invoke.parseArgs(LaunchGameArgs::class.java).gameCode
                require(GameCatalog.lookup(code) != null || ModuleManifest.is3dsGameCode(code))
                startActivityForResult(invoke, Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = "*/*"
                }, "linkChosen")
            } catch (_: Exception) { invoke.reject("Cannot select cartridge") }
        }
    }

    @ActivityCallback
    fun linkChosen(invoke: Invoke, result: ActivityResult) {
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null) {
            invoke.resolve(JSObject().apply { put("linked", false) })
            return
        }
        worker.execute {
            try {
                val code = invoke.parseArgs(LaunchGameArgs::class.java).gameCode
                val file = cartridgeAccess.associate(uri, code)
                invoke.resolve(JSObject().apply { put("linked", true); put("gameCode", code); put("path", file.absolutePath) })
            } catch (_: Exception) { invoke.reject("Cannot associate selected cartridge or insufficient storage") }
        }
    }

    @Command
    fun openLink(invoke: Invoke) {
        activity.runOnUiThread {
            try {
                val uri = Uri.parse(invoke.parseArgs(OpenLinkArgs::class.java).url)
                require(uri.scheme == "https" && uri.userInfo == null && uri.host in listOf("ierecomp.com", "discord.gg", "github.com"))
                // The Rust command already allows only the project's known pages.
                activity.startActivity(Intent(Intent.ACTION_VIEW, uri))
                invoke.resolve()
            } catch (_: Exception) { invoke.reject("Cannot open the selected link") }
        }
    }

    @Command
    fun openAccountLink(invoke: Invoke) {
        activity.runOnUiThread {
            try {
                val args = invoke.parseArgs(OpenAccountLinkArgs::class.java)
                val base = java.net.URI(args.base)
                val url = java.net.URI(args.url)
                val prefix = base.rawPath.orEmpty().trimEnd('/')
                require(base.scheme == "https" && base.host != null && base.rawUserInfo == null &&
                    base.rawQuery == null && base.rawFragment == null && url.scheme == "https" &&
                    base.host.equals(url.host, ignoreCase = true) && base.port == url.port && url.rawUserInfo == null &&
                    url.rawFragment == null && url.rawPath in listOf("$prefix/oauth/authorize", "$prefix/terms", "$prefix/privacy"))
                activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url.toASCIIString())))
                invoke.resolve()
            } catch (_: Exception) { invoke.reject("Cannot open the account browser") }
        }
    }

    @Command
    fun copyText(invoke: Invoke) {
        activity.runOnUiThread {
            try {
                val text = invoke.parseArgs(ClipboardArgs::class.java).text
                require(text.length <= 256 * 1024)
                val clipboard = activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                clipboard.setPrimaryClip(ClipData.newPlainText("IE Recomp", text))
                invoke.resolve()
            } catch (_: Exception) { invoke.reject("Cannot copy text") }
        }
    }

    @Command
    fun shareShot(invoke: Invoke) {
        worker.execute {
            try {
                val args = invoke.parseArgs(ShareShotArgs::class.java)
                require(args.moduleId.matches(Regex("[A-Za-z0-9_-]+")) && args.modified >= 0)
                val data = File(activity.filesDir.canonicalFile, "data")
                val edition = File(data, args.moduleId)
                val screenshots = File(edition, "screenshots")
                val source = File(args.path).absoluteFile
                // The Rust command already checked the exact edition and
                // snapshot timestamp; recheck before opening the share copy.
                require(data.canonicalFile == data && edition.canonicalFile == edition &&
                    screenshots.canonicalFile == screenshots && source.canonicalFile == source &&
                    source.parentFile == screenshots && source.isFile && source.lastModified() == args.modified)
                val mime = when (source.extension.lowercase()) {
                    "png" -> "image/png"
                    "bmp" -> "image/bmp"
                    else -> throw IllegalArgumentException("Not a screenshot")
                }
                require(source.length() in 1..(64L * 1024 * 1024))
                val cache = File(activity.cacheDir.canonicalFile, "ie-recomp-share").apply {
                    if (!isDirectory && !mkdir()) throw java.io.IOException("Cannot create share cache")
                    if (canonicalFile != absoluteFile || !isDirectory) throw java.io.IOException("Invalid share cache")
                }
                // A share target may start reading later. Keep the ephemeral
                // copy until another share ever runs after a full day.
                val now = System.currentTimeMillis()
                for (dir in cache.listFiles().orEmpty()) {
                    if (dir.isDirectory && dir.canonicalFile == dir.absoluteFile && dir.parentFile == cache &&
                        dir.name.matches(Regex("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")) &&
                        now - dir.lastModified() > 24L * 60 * 60 * 1000) {
                        // Only the existing expired temporary copies, never
                        // follow a link or remove unrelated files in the cache.
                        for (file in dir.listFiles().orEmpty()) {
                            if (file.isFile && file.canonicalFile == file.absoluteFile &&
                                file.extension.lowercase() in listOf("png", "bmp")) file.delete()
                        }
                        dir.delete()
                    }
                }
                val dir = File(cache, UUID.randomUUID().toString())
                if (!dir.mkdir()) throw java.io.IOException("Cannot create share folder")
                val file = File(dir, source.name)
                source.inputStream().use { input -> file.outputStream().use { output -> copyBounded(input, output, 64L * 1024 * 1024) } }
                require(source.lastModified() == args.modified && source.canonicalFile == source)
                val uri = FileProvider.getUriForFile(activity, activity.packageName + ".share", file)
                activity.runOnUiThread {
                    try {
                        activity.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).apply {
                            type = mime
                            putExtra(Intent.EXTRA_STREAM, uri)
                            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                            clipData = ClipData.newRawUri("IE Recomp", uri)
                        }, null))
                        // Only the share sheet was opened, not any external send.
                        invoke.resolve()
                    } catch (_: Exception) { invoke.reject("Cannot open screenshot share sheet") }
                }
            } catch (_: Exception) { invoke.reject("Cannot prepare selected screenshot") }
        }
    }

    @Command
    fun gameRunning(invoke: Invoke) {
        try {
            invoke.resolve(JSObject().apply { put("running", GameSession.running(activity.filesDir)) })
        } catch (ex: Exception) { invoke.reject("Cannot check the game session") }
    }

    @Command
    fun launchGame(invoke: Invoke) {
        try {
            val launch = config(invoke)
            if (launch.is3ds()) {
                val remembered = ModuleBridge.rememberedCartridge(activity, launch)
                if (remembered != null) {
                    // GameActivity still checks the exact cartridge SHA before
                    // loading the module. A missing/revoked URI uses the picker.
                    activity.runOnUiThread {
                        try {
                            activity.startActivity(ModuleBridge.buildLaunchIntent(activity, launch, remembered)
                                .putExtra(GameActivity.EXTRA_DIAGNOSTIC, invoke.parseArgs(LaunchGameArgs::class.java).diagnostic))
                            invoke.resolve()
                        } catch (_: Exception) {
                            ModuleBridge.forgetRememberedCartridge(activity, launch)
                            choosePlayCartridge(invoke)
                        }
                    }
                } else choosePlayCartridge(invoke)
            } else {
                activity.runOnUiThread {
                    try {
                        activity.startActivity(ModuleBridge.buildLaunchIntent(activity, launch)
                            .putExtra(GameActivity.EXTRA_DIAGNOSTIC, invoke.parseArgs(LaunchGameArgs::class.java).diagnostic))
                        invoke.resolve()
                    } catch (ex: Exception) { invoke.reject("Unable to start the selected game") }
                }
            }
        } catch (ex: Exception) {
            invoke.reject("Unable to prepare the selected game")
        }
    }

    private fun choosePlayCartridge(invoke: Invoke) {
        try {
            val pick = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION)
                type = "*/*"
            }
            startActivityForResult(invoke, pick, "cartridgeChosen")
        } catch (_: Exception) { invoke.reject("Unable to select cartridge") }
    }

    @ActivityCallback
    fun cartridgeChosen(invoke: Invoke, result: ActivityResult) {
        try {
            val data = result.data
            if (result.resultCode != Activity.RESULT_OK || data?.data == null) {
                invoke.reject("Cartridge selection cancelled")
                return
            }
            val uri = ModuleBridge.persistSelectedCartridge(activity, data) ?: run {
                invoke.reject("Cartridge selection unavailable")
                return
            }
            activity.startActivity(ModuleBridge.buildLaunchIntent(activity, config(invoke), uri)
                .putExtra(GameActivity.EXTRA_DIAGNOSTIC, invoke.parseArgs(LaunchGameArgs::class.java).diagnostic))
            invoke.resolve()
        } catch (ex: Exception) { invoke.reject("Unable to start the selected 3DS game") }
    }

    // Keep notice verification off both the UI and the preparation/transfer worker.
    // The verified snapshot is bounded by the native index and never resolves a caller path.
    private val noticeWorker = Executors.newSingleThreadExecutor()
    private var noticeSnapshot: PreparationNotices? = null

    @Command
    fun preparationNotices(invoke: Invoke) {
        noticeWorker.execute {
            try {
                val snapshot = noticeSnapshot ?: if (BuildConfig.EMBEDDED_PREPARATION_KIT) {
                    activity.assets.open("preparation.iekit").use {
                        PreparationNotices.fromEmbedded(it, BuildConfig.KIT_SHA256)
                    }
                } else ModuleBridge.openKit(activity).readNotices()
                if (snapshot.available) noticeSnapshot = snapshot
                val files = JSArray()
                for (file in snapshot.files) files.put(JSObject().apply {
                    put("id", file.id)
                    put("component", file.component)
                    put("version", file.version)
                    put("license", file.license)
                    put("name", file.path.substringAfterLast('/'))
                })
                invoke.resolve(JSObject().apply {
                    put("available", snapshot.available)
                    put("files", files)
                    put("missing", JSArray().apply { snapshot.missing.forEach { put(it) } })
                    put("notes", JSArray().apply { snapshot.notes.forEach { put(it) } })
                })
            } catch (ex: Exception) { invoke.reject("settings.preparationNoticesFailed") }
        }
    }

    @Command
    fun preparationNotice(invoke: Invoke) {
        noticeWorker.execute {
            try {
                val id = invoke.parseArgs(PreparationNoticeArgs::class.java).id
                require(id.matches(Regex("[0-9a-f]{64}")))
                val snapshot = noticeSnapshot ?: throw IllegalStateException("No verified notices")
                invoke.resolve(JSObject().apply { put("text", snapshot.read(id)) })
            } catch (ex: Exception) { invoke.reject("settings.preparationNoticesFailed") }
        }
    }

    @Command
    fun installedModules(invoke: Invoke) {
        worker.execute {
            try {
                val store = ModuleBridge.openStore(activity)
                val status = PrepareStatus(activity.filesDir).read()
                if (!status.active && !GameSession.running(activity.filesDir) && !preparing.get() && SystemClock.elapsedRealtime() >= startingUntil) {
                    store.recoverPendingReplacements()
                    // A recovered result without replacement authorization stays
                    // pending; the working library remains visible.
                    commitReadyModule(store, status)
                }
                val kit = ModuleBridge.openKit(activity)
                val result = JSArray()
                for (module in store.listInstalled()) {
                    result.put(JSObject().apply {
                        put("gameCode", module.manifest.gameCode)
                        put("moduleId", module.manifest.moduleId)
                        put("compatible", module.compatible)
                        put("preparationOrigin", store.preparationOriginStatus(module.manifest.moduleId, kit))
                    })
                }
                val cartridges = JSArray()
                for ((code, file) in cartridgeAccess.all()) cartridges.put(JSObject().apply {
                    put("gameCode", code)
                    put("path", file.absolutePath)
                })
                invoke.resolve(JSObject().apply {
                    put("cartridges", cartridges)
                    put("modules", result)
                    put("engineVersion", ModuleBridge.ENGINE_VERSION)
                    put("engine3dsVersion", ModuleBridge.ENGINE_3DS_VERSION)
                    put("preview", activity.packageName != ModuleBridge.HOST_APP_ID)
                })
            } catch (ex: Exception) {
                invoke.reject("Cannot read the installed modules")
            }
        }
    }
}
