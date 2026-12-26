package com.patrickhaahr.openhome.phone

import android.content.Context
import android.net.ConnectivityManager
import android.net.ConnectivityManager.NetworkCallback
import android.net.Network
import android.net.NetworkCapabilities

internal class WifiNetworks(context: Context) {
    private val connectivity = context.getSystemService(ConnectivityManager::class.java)

    fun active(): Network? =
        connectivity.activeNetwork?.takeIf { connectivity.getNetworkCapabilities(it)?.isWifi() == true }

    fun watch(changed: (Boolean) -> Unit): NetworkCallback {
        var connected = active() != null
        val callback =
            object : NetworkCallback() {
                override fun onCapabilitiesChanged(network: Network, capabilities: NetworkCapabilities) =
                    follow(capabilities.isWifi())

                override fun onLost(network: Network) = follow(false)

                private fun follow(now: Boolean) {
                    if (now == connected) return
                    connected = now
                    changed(now)
                }
            }
        connectivity.registerDefaultNetworkCallback(callback)
        return callback
    }

    fun unwatch(callback: NetworkCallback) = connectivity.unregisterNetworkCallback(callback)

    private fun NetworkCapabilities.isWifi() = hasTransport(NetworkCapabilities.TRANSPORT_WIFI)
}
