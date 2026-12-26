package com.patrickhaahr.openhome.phone

import android.net.Network
import java.io.IOException
import java.util.concurrent.TimeUnit
import kotlin.coroutines.resume
import kotlinx.coroutines.suspendCancellableCoroutine
import okhttp3.Call
import okhttp3.Callback
import okhttp3.Dispatcher
import okhttp3.Dns
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import org.json.JSONObject

private val JSON = "application/json".toMediaType()
private val KEY_CHARACTERS = '!'..'~'

internal class HomeServer(private val store: Store, private val wifi: WifiNetworks) {
    private val client by lazy {
        OkHttpClient.Builder()
            .dispatcher(Dispatcher().apply { maxRequestsPerHost = maxRequests })
            .connectTimeout(10, TimeUnit.SECONDS)
            .build()
    }

    suspend fun request(ask: String): Reply {
        val wanted = JSONObject(ask)
        val route = client.newBuilder()
        if (wanted.optBoolean("over_wifi")) route.bindTo(wifi.active() ?: return Reply.Refusal.NO_WIFI)
        val seconds = wanted.getLong("seconds")
        route.readTimeout(seconds, TimeUnit.SECONDS).writeTimeout(seconds, TimeUnit.SECONDS)
        if (wanted.optBoolean("once")) route.callTimeout(seconds, TimeUnit.SECONDS).retryOnConnectionFailure(false)

        val apiKey = wanted.text("api_key") ?: store.apiKey()
        if (apiKey == null || apiKey.any { it !in KEY_CHARACTERS }) return Reply.Refusal.NO_KEY
        val url = wanted.getString("url").toHttpUrlOrNull() ?: return Reply.Refusal.UNREACHABLE

        val method = wanted.getString("method")
        val body = if (method == "GET") null else wanted.text("body").orEmpty().toByteArray().toRequestBody(JSON)
        val request = Request.Builder().url(url).method(method, body).header("Authorization", "Bearer $apiKey")
        return route.build().newCall(request.build()).reply()
    }
}

private fun OkHttpClient.Builder.bindTo(network: Network) =
    socketFactory(network.socketFactory)
        .dns(
            object : Dns {
                override fun lookup(hostname: String) = network.getAllByName(hostname).toList()
            },
        )

private suspend fun Call.reply(): Reply =
    suspendCancellableCoroutine<Reply> { asker ->
        asker.invokeOnCancellation { cancel() }
        enqueue(
            object : Callback {
                override fun onFailure(call: Call, e: IOException) = asker.resume(Reply.Refusal.UNREACHABLE)

                override fun onResponse(call: Call, response: Response) = asker.resume(response.read())
            },
        )
    }

private fun Response.read(): Reply =
    try {
        use { Reply.Answer("$code\n${body!!.string()}") }
    } catch (_: IOException) {
        Reply.Refusal.UNREACHABLE
    }
