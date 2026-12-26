package com.patrickhaahr.openhome.phone;

import dev.bloodnative.Blood;
import java.nio.ByteBuffer;

final class MachineCode {
    private MachineCode() {}

    static boolean isLoaded() {
        return Blood.INSTANCE.getLoaded();
    }

    static String trap() {
        return Blood.INSTANCE.trap();
    }

    static long open(ByteBuffer out) {
        return Blood.INSTANCE.open(out);
    }

    static long step(long low, long high, ByteBuffer input, int length, ByteBuffer out) {
        return Blood.INSTANCE.step(low, high, input, length, out);
    }

    static long rest(long low, long high, ByteBuffer out) {
        return Blood.INSTANCE.rest(low, high, out);
    }

    static void close(long low, long high) {
        Blood.INSTANCE.close(low, high);
    }
}
