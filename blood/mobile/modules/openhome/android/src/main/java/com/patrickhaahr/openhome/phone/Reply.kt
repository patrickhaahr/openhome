package com.patrickhaahr.openhome.phone

internal sealed interface Reply {
    data class Answer(val text: String) : Reply

    enum class Refusal(val word: String) : Reply {
        UNREACHABLE("unreachable"),
        NO_WIFI("no-wifi"),
        NO_KEY("no-key"),
    }
}
