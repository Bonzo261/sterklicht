package nl.sterklicht.telefoon

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/** In de schoolstand gaat het licht vanzelf verder als de tablet opnieuw start, of na een update. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val expected = intent.action == Intent.ACTION_BOOT_COMPLETED ||
            intent.action == Intent.ACTION_MY_PACKAGE_REPLACED
        if (expected && School.read(context).on) {
            context.startForegroundService(Intent(context, CoreService::class.java))
        }
    }
}
