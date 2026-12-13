package com.patrickhaahr.openhome.ui.home

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.patrickhaahr.openhome.api.BacklightRgb
import com.patrickhaahr.openhome.api.BacklightSelection
import com.patrickhaahr.openhome.ui.CompactValueField
import com.patrickhaahr.openhome.ui.FieldShape
import com.patrickhaahr.openhome.ui.Panel
import com.patrickhaahr.openhome.ui.ProblemText
import com.patrickhaahr.openhome.ui.SectionTitle
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphIcon
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.design.SendingArc
import com.patrickhaahr.openhome.ui.design.key
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

private val THUMB_ROOM = 12.dp
private const val FULL_TURN = 360f

@Composable
internal fun BacklightInputs(state: BacklightState, select: (BacklightSelection) -> Unit) {
    val status = state.status
    val enabled = state.pending == null
    var red by remember { mutableStateOf("255") }
    var green by remember { mutableStateOf("0") }
    var blue by remember { mutableStateOf("0") }
    var brightness by remember { mutableStateOf("50") }
    val level = brightness.toIntOrNull()?.takeIf { it in 0..MAX_LEVEL }
    val rgb = listOf(red, green, blue).map { it.toIntOrNull()?.takeIf { channel -> channel in 0..MAX_CHANNEL } }
    val target = status?.intended
    val color = if (rgb.all { it != null }) BacklightRgb(rgb[0]!!, rgb[1]!!, rgb[2]!!) else null

    Panel(Modifier.fillMaxWidth(), padding = 14.dp) {
        SectionTitle("Color & brightness", Glyph.Sliders, Palette.Lilac)
        Text(
            "RGB channels: 0–255. Brightness: 0–100%. Edits apply only when you choose a control.",
            style = Type.Caption,
            color = Palette.Muted,
        )
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val diameter = (maxWidth * 0.46f).coerceAtMost(172.dp)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                HueWheel(
                    color = color?.toColor() ?: Palette.Faint,
                    onPick = { picked ->
                        red = (picked.red * MAX_CHANNEL).roundToInt().toString()
                        green = (picked.green * MAX_CHANNEL).roundToInt().toString()
                        blue = (picked.blue * MAX_CHANNEL).roundToInt().toString()
                    },
                    modifier = Modifier.size(diameter),
                )
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        CompactValueField(red, { red = it }, "Red", "R", KeyboardType.Number, false, Modifier.weight(1f))
                        CompactValueField(green, { green = it }, "Green", "G", KeyboardType.Number, false, Modifier.weight(1f))
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                        CompactValueField(blue, { blue = it }, "Blue", "B", KeyboardType.Number, false, Modifier.weight(1f))
                        Box(Modifier.weight(1f).height(58.dp).background(color?.toColor() ?: Palette.Raised, FieldShape))
                    }
                }
            }
        }
        if (color == null) ProblemText("Use a number from 0 to 255 for each channel.")
        ActionButton(
            Glyph.Check, "Apply RGB",
            { if (color != null && level != null) select(BacklightSelection.Color(color, level)) },
            Modifier.fillMaxWidth(),
            enabled = enabled && level != null && color != null,
        )
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            GlyphIcon(Glyph.Sun, tint = Palette.Sun, size = 22.dp)
            Dimmer(level = level ?: 0, onLevel = { brightness = it.toString() }, modifier = Modifier.weight(1f))
            CompactValueField(brightness, { brightness = it }, "Backlight brightness (0–100)", "%", KeyboardType.Number, false, Modifier.width(72.dp))
        }
        if (level == null) ProblemText("Brightness must be between 0 and 100%.")
        when {
            state.outdated -> Text("Status may be out of date. Refresh Backlight to check.", style = Type.Caption, color = Palette.Sun)
            status != null -> Text("Intended mode · ${status.label(target)}", style = Type.Caption, color = Palette.Muted)
        }
        ActionButton(
            Glyph.Check,
            "Apply brightness to intended mode",
            {
                when (target) {
                    is BacklightSelection.TvSync -> select(target.copy(brightness = level!!))
                    is BacklightSelection.Color -> select(target.copy(brightness = level!!))
                    is BacklightSelection.Effect -> select(target.copy(brightness = level!!))
                    else -> Unit
                }
            },
            Modifier.fillMaxWidth(),
            label = "Apply brightness",
            tone = KeyTone.Raised,
            enabled = enabled && level != null && target != null && target != BacklightSelection.Off,
        )
    }

    Panel(Modifier.fillMaxWidth(), padding = 14.dp) {
        SectionTitle("Available effects", Glyph.Sun, Palette.Lilac)
        if (status?.effects.isNullOrEmpty()) {
            Text("No effects reported. Refresh to check availability.", style = Type.Caption, color = Palette.Muted)
        }
        for (effect in status?.effects.orEmpty()) {
            val selected = (target as? BacklightSelection.Effect)?.effect == effect.id
            val colors = effectColors(effect.id)
            Row(
                Modifier
                    .fillMaxWidth()
                    .key(
                        "Backlight ${effect.name}",
                        { select(BacklightSelection.Effect(effect.id, level!!)) },
                        enabled = enabled && level != null,
                        shape = FieldShape,
                    )
                    .background(if (selected) Palette.Glow else Palette.Raised)
                    .semantics { this.selected = selected }
                    .padding(12.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Canvas(Modifier.size(34.dp)) { drawCircle(Brush.sweepGradient(colors + colors.first())) }
                Column(Modifier.weight(1f)) {
                    Text(effect.name, style = Type.Name, color = Palette.Ink)
                    Text(effect.description, style = Type.Caption, color = Palette.Muted)
                }
                if (selected) GlyphIcon(Glyph.Check, tint = Palette.Sun, size = 20.dp)
            }
        }
    }
}

@Composable
private fun HueWheel(color: Color, onPick: (Color) -> Unit, modifier: Modifier) {
    val hues = remember { (0..6).map { Color.hsv(it * 60f % FULL_TURN, 1f, 1f) } }
    val hsv = FloatArray(3)
    android.graphics.Color.RGBToHSV(
        (color.red * MAX_CHANNEL).roundToInt(),
        (color.green * MAX_CHANNEL).roundToInt(),
        (color.blue * MAX_CHANNEL).roundToInt(),
        hsv,
    )
    Canvas(
        modifier
            .pointerInput(Unit) {
                fun pick(position: Offset) {
                    val x = position.x - size.width / 2f
                    val y = position.y - size.height / 2f
                    val radius = min(size.width, size.height) / 2f - THUMB_ROOM.toPx()
                    val hue = (atan2(y, x) * 180f / PI.toFloat() + FULL_TURN) % FULL_TURN
                    onPick(Color.hsv(hue, (hypot(x, y) / radius).coerceIn(0f, 1f), 1f))
                }
                awaitEachGesture {
                    val down = awaitFirstDown()
                    down.consume()
                    pick(down.position)
                    while (true) {
                        val event = awaitPointerEvent()
                        val change = event.changes.first()
                        if (!change.pressed) break
                        if (change.positionChange() != Offset.Zero) {
                            change.consume()
                            pick(change.position)
                        }
                    }
                }
            },
    ) {
        val radius = size.minDimension / 2f - THUMB_ROOM.toPx()
        drawCircle(Brush.sweepGradient(hues), radius = radius)
        drawCircle(Brush.radialGradient(listOf(Color.White, Color.Transparent), center, radius), radius = radius)
        val turn = hsv[0] * PI.toFloat() / 180f
        val thumb = Offset(center.x + cos(turn) * hsv[1] * radius, center.y + sin(turn) * hsv[1] * radius)
        drawCircle(Palette.Ground, radius = 12.dp.toPx(), center = thumb)
        drawCircle(color, radius = 8.dp.toPx(), center = thumb)
    }
}

@Composable
internal fun Dimmer(level: Int, onLevel: (Int) -> Unit, modifier: Modifier, fill: Color = Palette.Sun) {
    Slider(
        value = level.toFloat(),
        onValueChange = { onLevel(it.roundToInt()) },
        valueRange = 0f..MAX_LEVEL.toFloat(),
        modifier = modifier.semantics { contentDescription = "Adjust brightness" },
        colors = SliderDefaults.colors(thumbColor = fill, activeTrackColor = fill, inactiveTrackColor = Palette.Line),
    )
}

private const val MAX_CHANNEL = 255
private const val MAX_LEVEL = 100

private val EFFECT_LIGHT =
    mapOf(
        "rainbow" to listOf(Color(0xFFFF3B30), Color(0xFF34C759), Color(0xFF0A84FF)),
        "aurora" to listOf(Color(0xFF30D5A0), Color(0xFF0A84FF), Color(0xFF64D2FF)),
        "forest" to listOf(Color(0xFF34C759), Color(0xFF8FB339), Color(0xFF1F7A4D)),
        "fire" to listOf(Color(0xFFFF3B30), Color(0xFFFF9F0A), Color(0xFFFFD60A)),
        "party" to listOf(Color(0xFFFF2D55), Color(0xFF0A84FF), Color(0xFFFFD60A)),
    )
private val DEFAULT_EFFECT_LIGHT = listOf(Palette.Sun, Color(0xFFFF9F0A), Color(0xFFFFF4C2))
private val TV_SYNC_LIGHT = listOf(Color(0xFFFF7A1A), Color(0xFF3A6EFF), Color(0xFFFF3B6A))

private fun effectColors(id: String) = EFFECT_LIGHT.entries.firstOrNull { id.contains(it.key, ignoreCase = true) }?.value ?: DEFAULT_EFFECT_LIGHT

private fun BacklightSelection?.lightColors(): List<Color> =
    when (this) {
        null, BacklightSelection.Off -> emptyList()
        is BacklightSelection.Color -> listOf(rgb.toColor())
        is BacklightSelection.TvSync -> TV_SYNC_LIGHT
        is BacklightSelection.Effect -> effectColors(effect)
    }

private fun BacklightRgb.toColor() = Color(red.coerceIn(0, MAX_CHANNEL), green.coerceIn(0, MAX_CHANNEL), blue.coerceIn(0, MAX_CHANNEL))

private fun BacklightSelection?.level(): Int? =
    when (this) {
        is BacklightSelection.Color -> brightness
        is BacklightSelection.Effect -> brightness
        is BacklightSelection.TvSync -> brightness
        else -> null
    }

@Composable
internal fun LitTv(intended: BacklightSelection?, sending: Boolean, stale: Boolean) {
    val colors = intended.lightColors()
    val level = intended.level()
    val moving = intended is BacklightSelection.Effect || intended is BacklightSelection.TvSync
    val angle = if (moving) {
        rememberInfiniteTransition(label = "light").animateFloat(
            0f,
            FULL_TURN,
            infiniteRepeatable(tween(9_000, easing = LinearEasing), RepeatMode.Restart),
            label = "light angle",
        )
    } else null
    Box(
        Modifier.fillMaxWidth().height(132.dp).clip(FieldShape).background(Palette.Ground),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.fillMaxSize()) { drawLight(colors, angle?.value ?: 0f, ((level ?: 80) / MAX_LEVEL.toFloat()).coerceIn(0.2f, 1f)) }
        val screen = RoundedCornerShape(6.dp)
        Column(
            Modifier.size(width = 158.dp, height = 88.dp).background(Palette.Ground, screen).border(1.dp, Palette.Line, screen),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            if (sending) {
                SendingArc(Modifier.size(32.dp))
            } else {
                Text("Intended", style = Type.Small, color = Palette.Muted)
                val value = when {
                    intended == BacklightSelection.Off -> "Off"
                    level != null -> "$level%"
                    intended is BacklightSelection.TvSync -> "TV Sync"
                    else -> "Unknown"
                }
                Text(value, style = Type.Title, color = if (stale) Palette.Muted else Palette.Ink)
            }
        }
    }
}

private fun DrawScope.drawLight(colors: List<Color>, angle: Float, strength: Float) {
    if (colors.isEmpty()) return
    val reach = size.width * 0.52f
    colors.forEachIndexed { index, color ->
        val turn = (angle + index * FULL_TURN / colors.size) * PI.toFloat() / 180f
        val drift = if (colors.size == 1) 0f else size.width * 0.14f
        val place = Offset(center.x + cos(turn) * drift, center.y + sin(turn) * drift * 0.4f)
        drawCircle(
            Brush.radialGradient(
                0f to color.copy(alpha = strength),
                0.55f to color.copy(alpha = strength * 0.75f),
                1f to Color.Transparent,
                center = place,
                radius = reach,
            ),
            radius = reach,
            center = place,
        )
    }
}
