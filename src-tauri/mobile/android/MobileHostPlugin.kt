package io.github.nassct.ierecomp

import android.app.Activity
import android.content.Intent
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
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class LaunchGameArgs {
    lateinit var gameCode: String
}

@InvokeArg
class PrepareArgs {
    lateinit var cartridge: String
    var expected: String? = null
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

/** Native game module inventory for the shared launcher. Does not fabricate installed games. */
@TauriPlugin
class MobileHostPlugin(private val activity: Activity) : Plugin(activity) {
    private val worker = Executors.newSingleThreadExecutor()
    private val preparing = AtomicBoolean(false)
    private val cancelled = AtomicBoolean(false)
    @Volatile private var startingUntil = 0L
    private var pendingCartridge: Uri? = null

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
                val code = String(head, 0x0C, 4, Charsets.ISO_8859_1)
                require(GameCatalog.lookup(code) != null) { "prepare.noGameKit" }
                require(args.expected == null || args.expected == code) { "prepare.cartridgeReadFailed" }
                if (GameSession.running(activity.filesDir)) throw IllegalStateException("prepare.closeGame")
                if (PrepareStatus(activity.filesDir).read().active) throw IllegalStateException("prepare.alreadyRunning")
                val kit = ModuleBridge.openKit(activity)
                if (!kit.isInstalled) {
                    if (KitDownload.validRelease(BuildConfig.KIT_URL)) {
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
                startCompiler(invoke, cartridge, String(head, 0x0C, 4, Charsets.ISO_8859_1), head)
            } catch (ex: Exception) { abortPreparation(invoke, ex.message) }
        }
    }

    private fun abortPreparation(invoke: Invoke, error: String?) {
        preparing.set(false)
        startingUntil = 0
        val safe = error?.takeIf { it.startsWith("prepare.") && it.matches(Regex("prepare\\.[a-zA-Z]+")) }
        invoke.reject(safe ?: "prepare.extractFailed")
    }

    private fun startCompiler(invoke: Invoke, uri: Uri, code: String, head: ByteArray) {
        val game = ModuleBridge.openKit(activity).gameOf(head)
            ?: throw IllegalArgumentException("prepare.noGameKit")
        activity.runOnUiThread {
            try {
                if (cancelled.get()) throw IllegalStateException("prepare.cancelled")
                startingUntil = SystemClock.elapsedRealtime() + 10_000
                ModuleBridge.startPreparing(activity, game, uri)
                preparing.set(false)
                invoke.resolve(JSObject().apply { put("gameCode", code) })
                if (Build.VERSION.SDK_INT >= 33) {
                    activity.requestPermissions(arrayOf("android.permission.POST_NOTIFICATIONS"), 23)
                }
            } catch (ex: Exception) { abortPreparation(invoke, ex.message) }
        }
    }

    @Command
    fun preparationStatus(invoke: Invoke) {
        worker.execute {
            try {
                val status = PrepareStatus(activity.filesDir).read()
                if (status.active) startingUntil = 0
                val running = status.active || preparing.get() || SystemClock.elapsedRealtime() < startingUntil
                if (!running && status.code == PhonePreparer.DONE && !GameSession.running(activity.filesDir)) {
                    // Validate and install completed output using the same ModuleStore as the
                    // native host. Never copy or delete a player's existing save directory.
                    val store = ModuleBridge.openStore(activity)
                    for (module in ModuleBridge.openPreparer(activity).readyModules()) store.installPrepared(module)
                }
                invoke.resolve(JSObject().apply {
                    put("running", running)
                    put("code", status.code)
                    put("percent", if (status.active || !running) status.percent else 0)
                })
            } catch (ex: Exception) { invoke.reject("prepare.replaceFailed") }
        }
    }

    @Command
    fun cancelPreparation(invoke: Invoke) {
        cancelled.set(true)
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

    private fun documentRoot(): File = File(activity.cacheDir, "ie-recomp-documents").apply {
        if (!isDirectory && !mkdirs()) throw java.io.IOException("Cannot create document cache")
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
                val uri = Uri.parse(args.uri)
                require(uri.scheme == "content")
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
                val uri = Uri.parse(args.uri)
                require(uri.scheme == "content")
                val file = File(args.source).canonicalFile
                require(file.parentFile?.parentFile == documentRoot().canonicalFile && file.isFile && file.length() <= args.maxBytes)
                // The system picker grants this specific destination; never write
                // a path supplied by a provider or the name of the original save.
                activity.contentResolver.openOutputStream(uri, "wt")?.use { output ->
                    file.inputStream().use { input -> copyBounded(input, output, args.maxBytes) }
                } ?: throw java.io.IOException("Cannot write selected document")
                invoke.resolve()
            } catch (ex: Exception) { invoke.reject("Cannot write selected document") }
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
                val pick = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = "*/*"
                }
                startActivityForResult(invoke, pick, "cartridgeChosen")
            } else {
                activity.runOnUiThread {
                    try {
                        activity.startActivity(ModuleBridge.buildLaunchIntent(activity, launch))
                        invoke.resolve()
                    } catch (ex: Exception) { invoke.reject("Unable to start the selected game") }
                }
            }
        } catch (ex: Exception) {
            invoke.reject("Unable to prepare the selected game")
        }
    }

    @ActivityCallback
    fun cartridgeChosen(invoke: Invoke, result: ActivityResult) {
        try {
            val uri = result.data?.data
            if (result.resultCode != Activity.RESULT_OK || uri == null) {
                invoke.reject("Cartridge selection cancelled")
                return
            }
            activity.startActivity(ModuleBridge.buildLaunchIntent(activity, config(invoke), uri))
            invoke.resolve()
        } catch (ex: Exception) { invoke.reject("Unable to start the selected 3DS game") }
    }

    @Command
    fun installedModules(invoke: Invoke) {
        worker.execute {
            try {
                val store = ModuleBridge.openStore(activity)
                // Recover a completed compiler output if Android ended the UI
                // process before it received the completion event.
                if (!PrepareStatus(activity.filesDir).read().active && !GameSession.running(activity.filesDir) && !preparing.get() && SystemClock.elapsedRealtime() >= startingUntil) {
                    for (module in ModuleBridge.openPreparer(activity).readyModules()) store.installPrepared(module)
                }
                val result = JSArray()
                for (module in store.listInstalled()) {
                    result.put(JSObject().apply {
                        put("gameCode", module.manifest.gameCode)
                        put("moduleId", module.manifest.moduleId)
                        put("compatible", module.compatible)
                    })
                }
                invoke.resolve(JSObject().apply {
                    put("modules", result)
                    put("engineVersion", ModuleBridge.ENGINE_VERSION)
                    put("engine3dsVersion", ModuleBridge.ENGINE_3DS_VERSION)
                })
            } catch (ex: Exception) {
                invoke.reject("Cannot read the installed modules")
            }
        }
    }
}
