package com.patrickhaahr.openhome.phone

import android.os.Build
import java.nio.ByteBuffer

private const val START = 1
private const val TIMER = 4
private const val REPLY = 7
private const val ANDROID = 1
private const val YES = 1
private const val NO = 0

internal sealed interface Event {
    val size: Int

    fun writeTo(out: ByteBuffer)

    data object StartWithoutScreen : Event {
        override val size = 14 * Int.SIZE_BYTES

        override fun writeTo(out: ByteBuffer) {
            out.putInt(START).putInt(ANDROID)
            val (width, height, scale, fontScale) = listOf(0f, 0f, 1f, 1f)
            out.putFloat(width).putFloat(height).putFloat(scale).putFloat(fontScale)
            val isDark = NO
            out.putInt(isDark)
            val (top, right, bottom, left) = listOf(0f, 0f, 0f, 0f)
            out.putFloat(top).putFloat(right).putFloat(bottom).putFloat(left)
            val keyboard = 0f
            val reducesMotion = YES
            out.putFloat(keyboard).putInt(reducesMotion).putInt(Build.VERSION.SDK_INT)
        }
    }

    data class TimeIsUp(val token: Int) : Event {
        override val size = 2 * Int.SIZE_BYTES

        override fun writeTo(out: ByteBuffer) {
            out.putInt(TIMER).putInt(token)
        }
    }

    class Answered(private val token: Int, private val ok: Boolean, private val status: Int, body: String) : Event {
        private val bytes = body.toByteArray()
        override val size = 5 * Int.SIZE_BYTES + padded(bytes.size)

        override fun writeTo(out: ByteBuffer) {
            out.putInt(REPLY).putInt(token).putInt(if (ok) YES else NO).putInt(status).putInt(bytes.size).put(bytes)
            out.position(out.position() + padded(bytes.size) - bytes.size)
        }
    }
}

internal sealed interface Order {
    data class Call(val token: Int, val service: String, val method: String, val arguments: String) : Order

    data class Wait(val token: Int, val millis: Long) : Order

    data class Forget(val token: Int) : Order
}

private object Operation {
    const val NAMES = 1
    const val CREATE = 2
    const val PROPS = 3
    const val CHILDREN = 4
    const val BOTH = 5
    const val ROOT = 6
    const val DROP = 7
    const val LISTEN = 8
    const val COMMAND = 9
    const val TIMER = 10
    const val CLEAR_TIMER = 11
    const val FRAME = 12
    const val ANIMATE = 13
    const val CALL = 14
    const val CANCEL = 15
    const val MEASURE = 16
    const val BACK = 17
    const val FOREIGN = 19
    const val VIEW_CALL = 20
    const val SUBSCRIBE = 23
}

private object PropKind {
    val WITHOUT_VALUE = setOf(0, 2, 3, 9, 16, 17)
    val ONE_WORD = setOf(1, 5, 7, 8, 15, 18)
    val THREE_WORDS = setOf(11, 12)
    val TEXT = setOf(4, 6, 14, 20, 21)
    const val TRANSFORM = 10
    const val NAME_LIST = 13
}

internal fun readOrders(words: ByteBuffer): List<Order> = buildList {
    while (words.hasRemaining()) {
        when (val operation = words.getInt() and 0xff) {
            Operation.CALL -> add(Order.Call(words.getInt(), words.text(), words.text(), words.text()))
            Operation.TIMER -> add(Order.Wait(words.getInt(), words.getFloat().toLong()))
            Operation.CANCEL, Operation.CLEAR_TIMER -> add(Order.Forget(words.getInt()))
            Operation.NAMES, Operation.LISTEN -> words.skip(1).skipText()
            Operation.CREATE, Operation.FOREIGN -> words.skip(2).skipProps().skipList()
            Operation.PROPS -> words.skip(1).skipProps()
            Operation.CHILDREN -> words.skip(1).skipList()
            Operation.BOTH -> words.skip(1).skipProps().skipList()
            Operation.ROOT, Operation.DROP, Operation.MEASURE, Operation.BACK -> words.skip(1)
            Operation.COMMAND -> words.skip(2).skipText()
            Operation.FRAME -> Unit
            Operation.ANIMATE -> words.skip(2)
            Operation.VIEW_CALL -> words.skip(1).skipText().skipText()
            Operation.SUBSCRIBE -> words.skip(1).skipText().skipText().skipText()
            else -> error("Blood sent the unknown operation $operation before byte ${words.position()}")
        }
    }
}

private fun ByteBuffer.skipProps(): ByteBuffer {
    repeat(getInt()) {
        when (val kind = getInt() ushr 16) {
            in PropKind.WITHOUT_VALUE -> Unit
            in PropKind.ONE_WORD -> skip(1)
            in PropKind.THREE_WORDS -> skip(3)
            in PropKind.TEXT -> skipText()
            PropKind.TRANSFORM -> skip(4)
            PropKind.NAME_LIST -> skipList()
            else -> error("Blood sent a property of the unknown kind $kind before byte ${position()}")
        }
    }
    return this
}

private fun ByteBuffer.skipList(): ByteBuffer = skip(getInt())

private fun ByteBuffer.skipText(): ByteBuffer = getInt().let { position(position() + padded(it)) as ByteBuffer }

private fun ByteBuffer.skip(words: Int): ByteBuffer = position(position() + words * Int.SIZE_BYTES) as ByteBuffer

private fun ByteBuffer.text(): String {
    val bytes = ByteArray(getInt())
    get(bytes)
    position(position() + padded(bytes.size) - bytes.size)
    return bytes.decodeToString()
}

private fun padded(bytes: Int): Int = (bytes + 3) and 3.inv()
