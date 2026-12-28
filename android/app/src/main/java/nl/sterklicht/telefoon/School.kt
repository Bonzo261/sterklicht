package nl.sterklicht.telefoon

import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import org.json.JSONObject
import java.io.File

/** De schoolstand, zoals de kern hem bewaart (zie `crates/app/src/school.rs`). */
class School private constructor(
    val on: Boolean,
    /** Sterklicht mag het startscherm van de tablet zijn. */
    val home: Boolean,
) {
    companion object {
        fun read(context: Context): School {
            val file = File(context.filesDir, "Sterklicht/schoolstand.json")
            if (!file.exists()) return School(on = false, home = false)
            // Onleesbaar? De schoolstand staat dan nog steeds aan.
            val home = runCatching { JSONObject(file.readText()).optBoolean("home") }.getOrDefault(false)
            return School(on = true, home = home)
        }

        /** Alleen in de schoolstand biedt Android Sterklicht aan als startscherm. */
        fun offerHome(context: Context, offer: Boolean) {
            val name = ComponentName(context, "nl.sterklicht.telefoon.Home")
            val state =
                if (offer) {
                    PackageManager.COMPONENT_ENABLED_STATE_ENABLED
                } else {
                    PackageManager.COMPONENT_ENABLED_STATE_DEFAULT
                }
            val manager = context.packageManager
            if (manager.getComponentEnabledSetting(name) != state) {
                manager.setComponentEnabledSetting(name, state, PackageManager.DONT_KILL_APP)
            }
        }
    }
}
