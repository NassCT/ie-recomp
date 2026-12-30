package io.github.nassct.ierecomp

import android.app.Activity
import android.content.Intent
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

/** Native game module inventory for the shared launcher. Does not fabricate installed games. */
@TauriPlugin
class MobileHostPlugin(private val activity: Activity) : Plugin(activity) {
    private fun config(invoke: Invoke): GameLaunchConfig {
        val code = invoke.parseArgs(LaunchGameArgs::class.java).gameCode
        val store = ModuleBridge.openStore(activity)
        val module = store.listInstalled().firstOrNull { it.compatible && it.manifest.gameCode == code }
            ?: throw IllegalArgumentException("The selected module is not installed")
        return store.prepareLaunch(module.manifest.moduleId)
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
        try {
            val result = JSArray()
            for (module in ModuleBridge.openStore(activity).listInstalled()) {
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
