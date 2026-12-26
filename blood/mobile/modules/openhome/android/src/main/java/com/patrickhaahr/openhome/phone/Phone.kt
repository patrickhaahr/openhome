package com.patrickhaahr.openhome.phone

import android.content.Context

internal class Phone private constructor(context: Context) {
    val store = Store(context)
    val wifi = WifiNetworks(context)
    val server = HomeServer(store, wifi)
    val alarm = RestAlarm(context)
    val delivery = Delivery(context)

    companion object {
        @Volatile private var ofThisProcess: Phone? = null

        fun of(context: Context): Phone =
            ofThisProcess ?: synchronized(this) {
                ofThisProcess ?: Phone(context.applicationContext).also { ofThisProcess = it }
            }
    }
}
