package com.patrickhaahr.openhome.phone

import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.TimeZone

private const val FIRST_OUTPUT_BYTES = 64 * 1024
private const val MILLIS_PER_MINUTE = 60_000

internal class BloodTrap(message: String) : IllegalStateException("Blood trapped: $message")

internal class BloodApp : AutoCloseable {
    private val low: Long
    private val high: Long
    private var output = words(FIRST_OUTPUT_BYTES)

    init {
        val handle = words(2 * Int.SIZE_BYTES)
        unlessTrapped(MachineCode.open(handle))
        low = handle.getInt(0).toUInt().toLong()
        high = handle.getInt(Int.SIZE_BYTES).toUInt().toLong()
    }

    fun step(event: Event): List<Order> {
        val time = System.currentTimeMillis()
        val input = words(3 * Int.SIZE_BYTES + event.size)
        input.putInt(time.toInt()).putInt((time ushr Int.SIZE_BITS).toInt())
        input.putInt(TimeZone.getDefault().getOffset(time) / MILLIS_PER_MINUTE)
        event.writeTo(input)

        var size = unlessTrapped(MachineCode.step(low, high, input, input.position(), output))
        if (size > output.capacity()) {
            output = words(2 * size)
            size = unlessTrapped(MachineCode.rest(low, high, output))
        }
        output.position(0).limit(size)
        return readOrders(output).also { output.clear() }
    }

    override fun close() = MachineCode.close(low, high)

    private fun unlessTrapped(answer: Long): Int {
        if (answer == 0L) throw BloodTrap(MachineCode.trap())
        return answer.toInt() and 3.inv()
    }
}

private fun words(size: Int): ByteBuffer = ByteBuffer.allocateDirect(size).order(ByteOrder.LITTLE_ENDIAN)
