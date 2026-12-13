package com.patrickhaahr.openhome.ui.design

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.keyframes
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type

object Motion {
    val Ease = CubicBezierEasing(0.2f, 0.7f, 0.1f, 1f)
    const val QUICK = 180
    const val PANEL = 320
}

enum class KeyTone(val fill: Color, val ink: Color) {
    Sun(Palette.Sun, Palette.OnSun),
    Panel(Palette.Panel, Palette.Ink),
    Confirmed(Palette.Pine, Palette.Mint),
    Raised(Palette.Raised, Palette.Ink),
    Bare(Color.Transparent, Palette.Ink),
    Quiet(Color.Transparent, Palette.Muted),
    Alarm(Palette.AlarmDeep, Palette.Alarm),
}

fun Modifier.pressable(source: MutableInteractionSource, depth: Float = 0.94f): Modifier =
    composed {
        val pressed by source.collectIsPressedAsState()
        val scale by animateFloatAsState(if (pressed) depth else 1f, tween(Motion.QUICK, easing = Motion.Ease), label = "press")
        graphicsLayer {
            scaleX = scale
            scaleY = scale
        }
    }

fun Modifier.key(
    description: String,
    onClick: () -> Unit,
    enabled: Boolean = true,
    shape: Shape = CircleShape,
    depth: Float = 0.94f,
): Modifier =
    composed {
        val source = remember { MutableInteractionSource() }
        val haptics = LocalHapticFeedback.current
        this
            .pressable(source, depth)
            .clip(shape)
            .clickable(
                interactionSource = source,
                indication = androidx.compose.foundation.LocalIndication.current,
                enabled = enabled,
                role = Role.Button,
                onClick = {
                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    onClick()
                },
            ).semantics { contentDescription = description }
    }

@Composable
fun GlyphKey(
    glyph: Glyph,
    description: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tone: KeyTone = KeyTone.Raised,
    size: Dp = 56.dp,
    glyphSize: Dp = size * 0.43f,
    shape: Shape = CircleShape,
    enabled: Boolean = true,
    dimmed: Boolean = !enabled,
    phase: CommandPhase = CommandPhase.Idle,
    pulse: Int = 0,
) {
    val alpha = if (dimmed) 0.32f else 1f
    CommandHalo(phase, pulse, modifier.size(size)) {
        Box(
            Modifier
                .fillMaxSize()
                .key(description, onClick, enabled, shape)
                .background(tone.fill.copy(alpha = tone.fill.alpha * alpha), shape),
            contentAlignment = Alignment.Center,
        ) {
            GlyphIcon(glyph, tint = tone.ink.copy(alpha = alpha), size = glyphSize)
        }
    }
}

@Composable
fun FigureKey(
    figure: String,
    description: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tone: KeyTone = KeyTone.Raised,
    size: Dp = 56.dp,
    enabled: Boolean = true,
    dimmed: Boolean = !enabled,
    phase: CommandPhase = CommandPhase.Idle,
    pulse: Int = 0,
) {
    val alpha = if (dimmed) 0.32f else 1f
    CommandHalo(phase, pulse, modifier.size(size)) {
        Box(
            Modifier
                .fillMaxSize()
                .key(description, onClick, enabled)
                .background(tone.fill.copy(alpha = tone.fill.alpha * alpha), CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                figure,
                style = Type.Name,
                color = tone.ink.copy(alpha = alpha),
                textAlign = TextAlign.Center,
                maxLines = 1,
                autoSize = TextAutoSize.StepBased(minFontSize = 12.sp, maxFontSize = 17.sp),
                modifier = Modifier.padding(horizontal = 4.dp).clearAndSetSemantics {},
            )
        }
    }
}

@Composable
fun ActionButton(
    glyph: Glyph?,
    description: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tone: KeyTone = KeyTone.Sun,
    enabled: Boolean = true,
    label: String = description,
    compact: Boolean = false,
) {
    val fill by animateColorAsState(if (enabled) tone.fill else Palette.Raised, tween(Motion.QUICK), label = "button")
    val ink = if (enabled) tone.ink else Palette.Faint
    val shape = RoundedCornerShape(if (compact) 12.dp else 16.dp)
    Row(
        modifier
            .heightIn(min = if (compact) 48.dp else 56.dp)
            .widthIn(min = 48.dp)
            .key(description, onClick, enabled, shape, depth = 0.98f)
            .background(fill)
            .padding(horizontal = if (compact) 12.dp else 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
    ) {
        glyph?.let { GlyphIcon(it, tint = ink, size = if (compact) 18.dp else 22.dp) }
        Text(
            text = label,
            style = if (compact) Type.Label else Type.Name,
            color = ink,
            textAlign = TextAlign.Center,
            modifier = if (label == description) Modifier.clearAndSetSemantics {} else Modifier,
        )
    }
}

@Composable
fun Choice(
    label: String,
    checked: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    glyph: Glyph? = null,
    description: String = label,
    enabled: Boolean = true,
) {
    val ink = if (checked) Palette.OnSun else Palette.Ink
    val fill by animateColorAsState(if (checked) Palette.Sun else Palette.Raised, tween(Motion.QUICK), label = "choice")
    Row(
        modifier
            .heightIn(min = 48.dp)
            .key(description, onClick, enabled, shape = RoundedCornerShape(12.dp))
            .background(fill)
            .semantics { stateDescription = if (checked) "Selected" else "Not selected" }
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
    ) {
        glyph?.let { GlyphIcon(it, tint = ink, size = 18.dp) }
        Text(label, style = Type.Label, color = ink, textAlign = TextAlign.Center, modifier = Modifier.clearAndSetSemantics {})
    }
}

enum class CommandPhase {
    Idle,
    Sending,
    Acknowledged,
    Failed,
}

@Composable
fun CommandHalo(phase: CommandPhase, pulse: Int, modifier: Modifier, content: @Composable () -> Unit) {
    val shake = remember { Animatable(0f) }
    val ripple = remember { Animatable(1f) }
    LaunchedEffect(phase, pulse) {
        when (phase) {
            CommandPhase.Failed ->
                shake.animateTo(
                    0f,
                    keyframes {
                        durationMillis = 360
                        -8f at 60
                        8f at 130
                        -5f at 200
                        4f at 280
                    },
                )
            CommandPhase.Acknowledged -> {
                ripple.snapTo(0f)
                ripple.animateTo(1f, tween(520, easing = Motion.Ease))
            }
            else -> Unit
        }
    }
    Box(modifier.graphicsLayer { translationX = shake.value * density }, contentAlignment = Alignment.Center) {
        content()
        if (phase == CommandPhase.Sending) SendingArc(Modifier.fillMaxSize())
        if (phase == CommandPhase.Failed) {
            Canvas(Modifier.fillMaxSize()) {
                drawCircle(Palette.Alarm, radius = size.minDimension / 2f - 1.dp.toPx(), style = Stroke(2.dp.toPx()))
            }
        }
        if (ripple.value < 1f) {
            Canvas(Modifier.fillMaxSize()) {
                drawCircle(
                    Palette.Sun.copy(alpha = 1f - ripple.value),
                    radius = size.minDimension / 2f * (1f + ripple.value * 0.35f),
                    style = Stroke(3.dp.toPx()),
                )
            }
        }
    }
}

@Composable
fun SendingArc(modifier: Modifier = Modifier, color: Color = Palette.Sun, stroke: Dp = 3.dp) {
    val spin = rememberInfiniteTransition(label = "sending")
    val angle by spin.animateFloat(
        0f,
        360f,
        infiniteRepeatable(tween(900, easing = LinearEasing), RepeatMode.Restart),
        label = "sending angle",
    )
    Canvas(modifier) {
        val width = stroke.toPx()
        drawArc(
            color = color,
            startAngle = angle,
            sweepAngle = 90f,
            useCenter = false,
            topLeft = Offset(width / 2f, width / 2f),
            size = androidx.compose.ui.geometry.Size(size.width - width, size.height - width),
            style = Stroke(width, cap = StrokeCap.Round),
        )
    }
}

class CommandTracker {
    private var lastKey by mutableIntStateOf(0)
    private var presses by mutableIntStateOf(0)

    val pulse: Int
        get() = presses

    fun press(id: String) {
        lastKey = id.hashCode()
        presses += 1
    }

    fun phase(id: String, busy: Boolean, acknowledged: Boolean, failed: Boolean): CommandPhase =
        when {
            lastKey != id.hashCode() -> CommandPhase.Idle
            busy -> CommandPhase.Sending
            failed -> CommandPhase.Failed
            acknowledged -> CommandPhase.Acknowledged
            else -> CommandPhase.Idle
        }
}

@Composable
fun MarkDot(color: Color, modifier: Modifier = Modifier, size: Dp = 8.dp) {
    Box(modifier.size(size).background(color, CircleShape))
}
