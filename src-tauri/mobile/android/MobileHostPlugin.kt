package io.github.nassct.ierecomp

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.SystemClock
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
