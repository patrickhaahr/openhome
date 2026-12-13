package com.patrickhaahr.openhome.ui.home

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.patrickhaahr.openhome.api.BacklightBedtimeUpdate
import com.patrickhaahr.openhome.api.BacklightProfileSource
import com.patrickhaahr.openhome.ui.FormField
import com.patrickhaahr.openhome.ui.Panel
import com.patrickhaahr.openhome.ui.ProblemText
import com.patrickhaahr.openhome.ui.ScreenHeader
import com.patrickhaahr.openhome.ui.ScreenMargin
import com.patrickhaahr.openhome.ui.SectionTitle
import com.patrickhaahr.openhome.ui.Toggle
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphIcon
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type
import java.time.LocalTime
import java.time.ZoneId

private val BEDTIME_RED = Color(0xFFFF3B30)
private val HOUSEHOLD_ZONE: ZoneId = ZoneId.of("Europe/Copenhagen")
private const val MINUTES_PER_DAY = 1440f
private const val FULL_TURN = 360f
private const val MIDNIGHT_DEGREES = -90f

@Composable
fun AdvancedBacklightScreen() {
    Column(Modifier.fillMaxSize().imePadding()) {
        ScreenHeader("Advanced Backlight")
        Column(
            Modifier.verticalScroll(rememberScrollState()).padding(horizontal = ScreenMargin).padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) { BacklightSection() }
    }
}

private fun minutesOf(text: String): Int? =
    runCatching {
        val (hours, minutes) = text.split(":").map { it.trim().toInt() }
        hours * 60 + minutes
    }.getOrNull()

@Composable
private fun BedtimeDial(start: String, end: String, active: Boolean, modifier: Modifier, content: @Composable () -> Unit) {
    val now = remember { LocalTime.now(HOUSEHOLD_ZONE).let { it.hour * 60 + it.minute } }
    Box(modifier, contentAlignment = Alignment.Center) {
        Canvas(Modifier.fillMaxSize()) {
            val stroke = 10.dp.toPx()
            val inset = stroke / 2f
            val arcSize = Size(size.width - stroke, size.height - stroke)
            drawCircle(Palette.Raised, radius = size.minDimension / 2f - inset, style = Stroke(stroke))
            repeat(24) { hour ->
                val turn = Math.toRadians((hour * 15 - 90).toDouble())
                val radius = size.minDimension / 2f - stroke - 5.dp.toPx()
                val point = Offset(center.x + (radius * Math.cos(turn)).toFloat(), center.y + (radius * Math.sin(turn)).toFloat())
                drawCircle(if (hour % 6 == 0) Palette.Ink else Palette.Faint, if (hour % 6 == 0) 2.dp.toPx() else 1.dp.toPx(), point)
            }
            val from = minutesOf(start)
            val to = minutesOf(end)
            if (from != null && to != null) {
                val sweep = ((to - from + MINUTES_PER_DAY.toInt()) % MINUTES_PER_DAY.toInt()) / MINUTES_PER_DAY * FULL_TURN
                drawArc(
                    color = if (active) BEDTIME_RED else Palette.Faint,
                    startAngle = MIDNIGHT_DEGREES + from / MINUTES_PER_DAY * FULL_TURN,
                    sweepAngle = sweep,
                    useCenter = false,
                    topLeft = Offset(inset, inset),
                    size = arcSize,
                    style = Stroke(stroke, cap = StrokeCap.Round),
                )
            }
            val turn = Math.toRadians((MIDNIGHT_DEGREES + now / MINUTES_PER_DAY * FULL_TURN).toDouble())
            val radius = size.minDimension / 2f - inset
            drawCircle(
                Palette.Sun,
                radius = 4.dp.toPx(),
                center = Offset(center.x + (radius * Math.cos(turn)).toFloat(), center.y + (radius * Math.sin(turn)).toFloat()),
            )
        }
        content()
    }
}

@Composable
internal fun AdvancedBacklightInputs(
    state: BacklightState,
    saveBedtime: (BacklightBedtimeUpdate) -> Unit,
    saveProfile: (BacklightProfileSource) -> Unit,
) {
    val status = state.status
    val enabled = state.pending == null
    val bedtime = status?.bedtime
    if (bedtime != null) {
        var active by remember(bedtime) { mutableStateOf(bedtime.enabled) }
        var start by remember(bedtime) { mutableStateOf(bedtime.start) }
        var end by remember(bedtime) { mutableStateOf(bedtime.end) }
        var brightness by remember(bedtime) { mutableStateOf(bedtime.brightness.toString()) }
        val level = brightness.toIntOrNull()?.takeIf { it in 0..100 }
        Panel(Modifier.fillMaxWidth()) {
            SectionTitle("Bedtime routine", Glyph.Moon, Palette.Lilac) {
                Toggle(active, { active = it }, "Enable bedtime window", enabled = enabled)
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                BedtimeDial(start, end, active, Modifier.size(112.dp)) {
                    GlyphIcon(Glyph.Moon, tint = if (active) Palette.Alarm else Palette.Faint, size = 32.dp)
                }
                Text(
                    "OpenHome selects red during the enabled window and TV Sync outside it.",
                    style = Type.Caption,
                    color = Palette.Muted,
                    modifier = Modifier.weight(1f).semantics {
                        contentDescription = "Europe/Copenhagen time, including overnight windows. OpenHome selects red during the enabled window and TV Sync outside it. Scheduling and manual override expiry stay on the server."
                    },
                )
            }
            Text("Europe/Copenhagen", style = Type.Label, color = Palette.Lilac)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FormField(
                    start, { start = it }, "Start (HH:MM)",
                    modifier = Modifier.weight(1f), enabled = enabled, keyboardType = KeyboardType.Ascii, well = Palette.Raised,
                )
                FormField(
                    end, { end = it }, "End (HH:MM)",
                    modifier = Modifier.weight(1f), enabled = enabled, keyboardType = KeyboardType.Ascii, well = Palette.Raised,
                )
            }
            Text("Red brightness", style = Type.Label, color = Palette.Muted)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Dimmer(
                    level = level ?: 0,
                    onLevel = { brightness = it.toString() },
                    fill = BEDTIME_RED,
                    modifier = Modifier.weight(1f),
                )
                FormField(
                    brightness, { brightness = it }, "Bedtime red brightness (0–100)", caption = "%",
                    modifier = Modifier.width(78.dp), enabled = enabled, keyboardType = KeyboardType.Number, well = Palette.Raised,
                )
            }
            if (level == null) ProblemText("Brightness must be between 0 and 100%.")
            ActionButton(
                Glyph.Check,
                "Save bedtime routine",
                { saveBedtime(BacklightBedtimeUpdate(active.takeIf { it != bedtime.enabled }, start, end, level!!)) },
                modifier = Modifier.fillMaxWidth(),
                enabled = enabled && level != null && start.isNotBlank() && end.isNotBlank(),
            )
        }
    }
    BacklightFeedback(state)
    Panel(Modifier.fillMaxWidth()) {
        val profile = when (status?.setup) {
            "ready" -> "Ready"
            "incomplete" -> "Setup required"
            else -> "Unknown — refresh status"
        }
        SectionTitle("TV Sync setup", Glyph.Tv, Palette.Mint)
        Text(
            profile,
            style = Type.Label,
            color = if (status?.setup == "ready") Palette.Mint else Palette.Alarm,
            modifier = Modifier.semantics { contentDescription = "Profile: $profile" },
        )
        Text(
            "Capture saves the controller's current TV Sync settings. Activate TV Sync on the controller first. Off remains available in everyday controls during setup.",
            style = Type.Caption,
            color = Palette.Muted,
        )
        ActionButton(
            Glyph.Capture, "Capture TV Sync profile", { saveProfile(BacklightProfileSource.Capture) },
            Modifier.fillMaxWidth(), tone = KeyTone.Raised, enabled = enabled,
        )
        Text(
            "Recovery uses the server's private backup. OpenHome checks that it is valid and belongs to the configured controller. Saving a profile does not confirm light output; restoration remains server-owned.",
            style = Type.Caption,
            color = Palette.Muted,
        )
        ActionButton(
            Glyph.Restore, "Recover TV Sync backup", { saveProfile(BacklightProfileSource.Backup) },
            Modifier.fillMaxWidth(), tone = KeyTone.Raised, enabled = enabled,
        )
    }
}
