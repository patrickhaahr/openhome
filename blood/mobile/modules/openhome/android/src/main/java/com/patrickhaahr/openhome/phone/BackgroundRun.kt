package com.patrickhaahr.openhome.phone

import java.util.concurrent.Executors
import kotlin.time.Duration.Companion.minutes
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.cancelChildren
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONArray

private const val OK = 200
private const val NO_STATUS = 0
private const val NOT_FOUND = 404
private val LIMIT = 8.minutes

internal suspend fun deliverWithoutScreen(phone: Phone): Outcome =
    Executors.newSingleThreadExecutor().asCoroutineDispatcher().use { theOnlyThreadThatMayTouchTheApp ->
        withContext(theOnlyThreadThatMayTouchTheApp) {
            withTimeoutOrNull(LIMIT) {
                BloodApp().use { app -> coroutineScope { BackgroundRun(phone, app, this).untilDone() } }
            } ?: Outcome.WORK_REMAINS
        }
    }

private class BackgroundRun(private val phone: Phone, private val app: BloodApp, private val scope: CoroutineScope) {
    private val events = Channel<Event>(Channel.UNLIMITED)
    private val underWay = mutableMapOf<Int, Job>()

    suspend fun untilDone(): Outcome {
        var event: Event = Event.StartWithoutScreen
        while (true) {
            val outcomes = app.step(event).mapNotNull { follow(it) }
            if (outcomes.isNotEmpty()) {
                scope.coroutineContext.cancelChildren()
                return outcomes.last()
            }
            event = events.receive()
        }
    }

    private suspend fun follow(order: Order): Outcome? {
        when (order) {
            is Order.Call -> return call(order)
            is Order.Forget -> underWay.remove(order.token)?.cancel()
            is Order.Wait ->
                underWay[order.token] = scope.launch {
                    delay(order.millis)
                    events.send(Event.TimeIsUp(order.token))
                }
        }
        return null
    }

    private suspend fun call(call: Order.Call): Outcome? {
        when ("${call.service}.${call.method}") {
            "background.done" ->
                return if (JSONArray(call.arguments).getBoolean(0)) Outcome.WORK_REMAINS else Outcome.DELIVERED
            "store.read" -> call.answer(OK, phone.store.read())
            "store.write" -> call.answer(phone.store.write(call.firstArgument()))
            "fitness.request" ->
                underWay[call.token] = scope.launch { call.answer(phone.server.request(call.firstArgument())) }
            else -> call.answer(NOT_FOUND, "${call.service}.${call.method} needs the screen")
        }
        return null
    }

    private suspend fun Order.Call.answer(reply: Reply) =
        when (reply) {
            is Reply.Answer -> answer(OK, reply.text)
            is Reply.Refusal -> answer(NO_STATUS, reply.word)
        }

    private suspend fun Order.Call.answer(status: Int, body: String) {
        if (token != 0) events.send(Event.Answered(token, status == OK, status, body))
    }
}

private fun Order.Call.firstArgument(): String = JSONArray(arguments).getJSONObject(0).toString()
