package com.patrickhaahr.openhome.phone

import android.net.ConnectivityManager.NetworkCallback
import expo.modules.kotlin.Promise
import expo.modules.kotlin.exception.toCodedException
import expo.modules.kotlin.functions.Coroutine
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition
import kotlinx.coroutines.launch

private const val DONE = ""

class OpenHomeModule : Module() {
    private val phone by lazy { Phone.of(requireNotNull(appContext.reactContext)) }
    private var wifiWatch: NetworkCallback? = null

    override fun definition() = ModuleDefinition {
        Name("OpenHome")
        Events("wifi")

        AsyncFunction("read") Coroutine { ->
            phone.delivery.stopForScreen()
            phone.store.read()
        }
        AsyncFunction("write") { batch: String, promise: Promise ->
            appContext.modulesQueue.launch {
                try {
                    promise.settle(phone.store.write(batch))
                } catch (unwritten: Exception) {
                    promise.reject(unwritten.toCodedException())
                }
            }
        }
        AsyncFunction("rest") Coroutine { hasWork: Boolean ->
            phone.delivery.takeOverFromScreen(hasWork)
            DONE
        }

        AsyncFunction("request") { ask: String, promise: Promise ->
            appContext.backgroundCoroutineScope.launch {
                promise.settle(phone.server.request(ask))
            }
        }

        AsyncFunction("ringAt") { deadline: Long ->
            phone.alarm.ringAt(deadline)
            DONE
        }
        AsyncFunction("silence") {
            phone.alarm.silence()
            DONE
        }

        Function("isOnWifi") { phone.wifi.active() != null }
        OnStartObserving("wifi") {
            wifiWatch = phone.wifi.watch { sendEvent("wifi", mapOf("connected" to it)) }
        }
        OnStopObserving("wifi") {
            wifiWatch?.let(phone.wifi::unwatch)
            wifiWatch = null
        }
    }
}

private fun Promise.settle(reply: Reply) =
    when (reply) {
        is Reply.Answer -> resolve(reply.text)
        is Reply.Refusal -> reject(reply.word, reply.word, null)
    }
