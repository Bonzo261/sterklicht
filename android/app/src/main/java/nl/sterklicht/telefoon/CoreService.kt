package nl.sterklicht.telefoon

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager

/**
 * Houdt Sterklicht draaiend, ook als je naar een andere app gaat of het scherm
 * uit gaat. Zolang hij loopt staat er een melding, met een knop om te stoppen.
 */
class CoreService : Service() {
    private val releases = mutableListOf<() -> Unit>()
    private lateinit var connectivity: ConnectivityManager

    /** Kabel en wifi die er nu zijn, met hun adressen. */
    private val networks = LinkedHashMap<Network, String>()
    private var bound: Pair<Network, String>? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        connectivity = getSystemService(ConnectivityManager::class.java)
        showNotification()
        holdLocks()
        followNetwork()
        val english = resources.configuration.locales[0].language != "nl"
        Core.launch(filesDir.absolutePath, english)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            Core.shutdown {
                stopForeground(STOP_FOREGROUND_REMOVE)
                stopSelf()
            }
            return START_NOT_STICKY
        }
        // De schoolstand kan net aan- of uitgezet zijn: dan verandert de knop Stoppen.
        showNotification()
        // Ruimt Android de app op, dan moet het licht op een school vanzelf terugkomen.
        return if (School.read(this).on) START_STICKY else START_NOT_STICKY
    }

    override fun onDestroy() {
        releases.forEach { it() }
        releases.clear()
        connectivity.bindProcessToNetwork(null)
        super.onDestroy()
    }

    private fun showNotification() {
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, getString(R.string.channel), NotificationManager.IMPORTANCE_LOW),
        )
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        val stop = PendingIntent.getService(
            this, 1, Intent(this, CoreService::class.java).setAction(ACTION_STOP), PendingIntent.FLAG_IMMUTABLE,
        )
        val builder = Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(getString(R.string.running))
            .setContentText(getString(R.string.tap_to_open))
            .setContentIntent(open)
            .setOngoing(true)
        // Op een school is stoppen iets voor achter de pincode.
        if (!School.read(this).on) {
            builder.addAction(Notification.Action.Builder(null, getString(R.string.stop), stop).build())
        }
        val notification = builder.build()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(1, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)
        } else {
            startForeground(1, notification)
        }
    }

    /** Processor en wifi wakker houden; multicast is nodig om de pc te vinden. */
    private fun holdLocks() {
        val power = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "sterklicht:show")
        power.setReferenceCounted(false)
        // Zonder tijdslimiet: een voorstelling duurt zo lang als hij duurt.
        @Suppress("WakelockTimeout")
        power.acquire()
        releases += { power.release() }

        val wifi = applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
        val modes = buildList {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) add(WifiManager.WIFI_MODE_FULL_LOW_LATENCY)
            // De snelle stand werkt alleen met het scherm aan; deze ook met het scherm uit.
            @Suppress("DEPRECATION")
            add(WifiManager.WIFI_MODE_FULL_HIGH_PERF)
        }
        for (mode in modes) {
            val lock = wifi.createWifiLock(mode, "sterklicht:wifi$mode")
            lock.setReferenceCounted(false)
            lock.acquire()
            releases += { lock.release() }
        }
        val multicast = wifi.createMulticastLock("sterklicht:zoeken")
        multicast.setReferenceCounted(false)
        multicast.acquire()
        releases += { multicast.release() }
    }

    /**
     * Stuurt alles over de kabel, of anders over wifi. Een netwerk met alleen
     * nodes heeft geen internet; Android zou anders de mobiele verbinding kiezen.
     */
    private fun followNetwork() {
        val request = NetworkRequest.Builder()
            .addTransportType(NetworkCapabilities.TRANSPORT_ETHERNET)
            .addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
            .removeCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
            .removeCapability(NetworkCapabilities.NET_CAPABILITY_TRUSTED)
            .removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)
            .build()
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onLinkPropertiesChanged(network: Network, properties: LinkProperties) {
                networks[network] = properties.linkAddresses.map { it.toString() }.sorted().joinToString()
                chooseNetwork()
            }

            override fun onLost(network: Network) {
                networks.remove(network)
                chooseNetwork()
            }
        }
        connectivity.registerNetworkCallback(request, callback, Handler(Looper.getMainLooper()))
        releases += { connectivity.unregisterNetworkCallback(callback) }
    }

    private fun chooseNetwork() {
        val best = networks.entries.firstOrNull { isCable(it.key) } ?: networks.entries.firstOrNull()
        val next = best?.let { it.key to it.value }
        if (next == bound) return
        bound = next
        connectivity.bindProcessToNetwork(next?.first)
        Core.networkMoved()
    }

    private fun isCable(network: Network): Boolean =
        connectivity.getNetworkCapabilities(network)
            ?.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) == true

    companion object {
        private const val CHANNEL = "show"
        const val ACTION_STOP = "nl.sterklicht.telefoon.STOP"
    }
}
