package com.patrickhaahr.openhome.ui.workout

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import com.patrickhaahr.openhome.fitness.REST_STEP_SECONDS
import com.patrickhaahr.openhome.fitness.RestTimer
import com.patrickhaahr.openhome.fitness.RestTimers
import com.patrickhaahr.openhome.ui.ScreenMargin
import com.patrickhaahr.openhome.ui.appViewModel
import com.patrickhaahr.openhome.ui.design.FigureKey
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphIcon
import com.patrickhaahr.openhome.ui.design.GlyphKey
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.design.Motion
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type
import kotlin.math.ceil
import kotlin.math.max
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

private const val MILLIS_PER_SECOND = 1_000L
private const val SECONDS_PER_MINUTE = 60L
private val KEY = 48.dp

private sealed interface RestDisplay {
    val exerciseId: Long
    val exerciseName: String

    data class Running(
        override val exerciseId: Long,
        override val exerciseName: String,
        val remainingSeconds: Long,
    ) : RestDisplay

    data class Over(override val exerciseId: Long, override val exerciseName: String) : RestDisplay
}

private fun RestTimer.displays(): Flow<RestDisplay> =
    flow {
        while (true) {
            val remainingMillis = deadlineAt - System.currentTimeMillis()
            if (remainingMillis <= 0) {
                emit(RestDisplay.Over(exerciseId, exerciseName))
                return@flow
            }
            emit(RestDisplay.Running(exerciseId, exerciseName, ceil(remainingMillis / MILLIS_PER_SECOND.toDouble()).toLong()))
            delay(remainingMillis % MILLIS_PER_SECOND + 1)
        }
    }

private class RestTimerViewModel(private val timers: RestTimers, private val saveScope: CoroutineScope) : ViewModel() {
    @OptIn(ExperimentalCoroutinesApi::class)
    val display: StateFlow<RestDisplay?> =
        timers.observe()
            .flatMapLatest { timer -> timer?.displays() ?: flowOf(null) }
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

    fun adjust(exerciseId: Long, deltaSeconds: Long) {
        saveScope.launch { timers.adjust(exerciseId, deltaSeconds) }
    }

    fun turnOff(exerciseId: Long) {
        saveScope.launch { timers.setEnabled(exerciseId, enabled = false) }
    }

    fun end() {
        saveScope.launch { timers.end() }
    }
}

@Composable
fun RestTimerBar() {
    val viewModel = appViewModel { RestTimerViewModel(it.restTimers, it.saveScope) }
    val display by viewModel.display.collectAsStateWithLifecycle()
    when (val current = display) {
        null -> Unit
        is RestDisplay.Running -> RunningBar(current, viewModel)
        is RestDisplay.Over -> OverBar(current, viewModel)
    }
}

@Composable
private fun RunningBar(rest: RestDisplay.Running, viewModel: RestTimerViewModel) {
    var longest by remember(rest.exerciseId) { mutableLongStateOf(rest.remainingSeconds) }
    longest = max(longest, rest.remainingSeconds)
    val left by animateFloatAsState(
        rest.remainingSeconds.toFloat() / max(longest, 1L),
        tween(Motion.PANEL, easing = Motion.Ease),
        label = "rest left",
    )
    Column(Modifier.fillMaxWidth().background(Palette.Panel)) {
        Canvas(Modifier.fillMaxWidth().height(3.dp)) {
            drawRect(Palette.Line)
            drawRect(Palette.Mint, Offset.Zero, Size(size.width * left, size.height))
        }
        BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp)) {
            val stacked = maxWidth < 204.dp + 86.dp * LocalDensity.current.fontScale
            val label = "Rest · ${rest.exerciseName}"
            val time = formatRest(rest.remainingSeconds)
            if (stacked) {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Text(time, style = Type.Figure, color = Palette.Mint)
                        Text(label, style = Type.Label, color = Palette.Ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    RestActions(rest, viewModel, Modifier.fillMaxWidth())
                }
            } else {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f).padding(start = 4.dp)) {
                        Text(label, style = Type.Small, color = Palette.Muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(time, style = Type.Title, color = Palette.Mint)
                    }
                    RestActions(rest, viewModel)
                }
            }
        }
    }
}

@Composable
private fun RestActions(rest: RestDisplay.Running, viewModel: RestTimerViewModel, modifier: Modifier = Modifier) {
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(4.dp, Alignment.End)) {
        FigureKey("−15", "Less rest", { viewModel.adjust(rest.exerciseId, -REST_STEP_SECONDS) }, size = KEY)
        FigureKey("+15", "More rest", { viewModel.adjust(rest.exerciseId, REST_STEP_SECONDS) }, size = KEY)
        GlyphKey(Glyph.Skip, "Skip rest", viewModel::end, tone = KeyTone.Confirmed, size = KEY)
        GlyphKey(
            Glyph.TimerOff, "Turn off rest for ${rest.exerciseName}",
            { viewModel.turnOff(rest.exerciseId) }, tone = KeyTone.Quiet, size = KEY,
        )
    }
}

@Composable
private fun OverBar(rest: RestDisplay.Over, viewModel: RestTimerViewModel) {
    Row(
        Modifier.fillMaxWidth().background(Palette.Pine).padding(horizontal = ScreenMargin, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        GlyphIcon(Glyph.Timer, tint = Palette.Mint, size = 28.dp)
        Column(Modifier.weight(1f)) {
            Text("Rest over", style = Type.Name, color = Palette.Mint, modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            Text(
                rest.exerciseName, style = Type.Caption, color = Palette.Ink, maxLines = 1, overflow = TextOverflow.Ellipsis,
                modifier = Modifier.semantics { contentDescription = "Rest · ${rest.exerciseName}" },
            )
        }
        GlyphKey(Glyph.Check, "Dismiss rest", viewModel::end, tone = KeyTone.Panel, size = KEY)
    }
}

internal fun formatRest(seconds: Long): String =
    "${seconds / SECONDS_PER_MINUTE}:${(seconds % SECONDS_PER_MINUTE).toString().padStart(2, '0')}"
