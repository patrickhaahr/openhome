package com.patrickhaahr.openhome.ui.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.patrickhaahr.openhome.api.BacklightSelection
import com.patrickhaahr.openhome.api.BacklightStatus
import com.patrickhaahr.openhome.ui.Panel
import com.patrickhaahr.openhome.ui.ProblemTag
import com.patrickhaahr.openhome.ui.SectionTitle
import com.patrickhaahr.openhome.ui.appViewModel
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.Choice
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphKey
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type
import java.time.Instant
import kotlinx.coroutines.delay

private const val STALE_AFTER_SECONDS = 30L

@Composable
fun BacklightSection(onOpenAdvanced: (() -> Unit)? = null) {
    val advanced = onOpenAdvanced == null
    val model: BacklightViewModel = appViewModel { BacklightViewModel(it.setup, it.homeHttpClient) }
    val state by model.state.collectAsStateWithLifecycle()
    LaunchedEffect(model) { model.load() }
    var now by remember { mutableStateOf(Instant.now()) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(5000)
            now = Instant.now()
        }
    }
    val status = state.status
    val enabled = state.pending == null
    val observationOld = status.observationIsOld(state.outdated, now)
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        if (advanced) AdvancedBacklightInputs(state, model::saveBedtime, model::saveProfile)
        Panel(Modifier.fillMaxWidth(), padding = 14.dp, arrangement = Arrangement.spacedBy(10.dp)) {
            SectionTitle("Backlight", Glyph.Sun, Palette.Lilac) {
                GlyphKey(Glyph.Refresh, "Refresh Backlight status", model::refresh, tone = KeyTone.Quiet, size = 48.dp, enabled = enabled)
                if (onOpenAdvanced != null) {
                    ActionButton(
                        null, "Advanced Backlight", onOpenAdvanced,
                        tone = KeyTone.Raised, label = "Advanced", enabled = enabled, compact = true,
                    )
                }
            }
            LitTv(status?.intended, sending = !enabled, stale = observationOld)
            if (!advanced) {
                BacklightFeedback(state)
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    @Composable
                    fun mode(label: String, chosen: Boolean, onClick: () -> Unit) {
                        Choice(
                            label, chosen, onClick,
                            modifier = Modifier.weight(if (label == "Off") 0.7f else 1f).semantics { selected = chosen },
                            description = "Backlight $label",
                            enabled = enabled,
                        )
                    }
                    mode("Off", status?.intended == BacklightSelection.Off) { model.select(BacklightSelection.Off) }
                    mode("TV Sync", status?.intended is BacklightSelection.TvSync) { model.select(BacklightSelection.TvSync()) }
                    mode("Automatic", status?.control_source == "automatic") { model.automatic() }
                }
                Text("Automatic returns to the server routine. TV Sync restores its saved brightness.", style = Type.Caption, color = Palette.Muted)
            }
            if (status != null) {
                BacklightFacts(status, state.outdated, observationOld)
            } else if (enabled) {
                Text("Backlight status unavailable. Refresh to try again.", style = Type.Caption, color = Palette.Muted)
            }
        }
        if (!advanced) BacklightInputs(state, model::select)
    }
}

@Composable
internal fun BacklightFeedback(state: BacklightState) {
    val notice = state.pending?.let { "$it…" } ?: state.message
    if (notice != null) {
        Text(
            notice,
            style = Type.Label,
            color = if (state.pending != null) Palette.Sun else Palette.Mint,
            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
        )
    }
    state.problem?.let { ProblemTag(it) }
}

private fun BacklightStatus?.observationIsOld(outdated: Boolean, now: Instant): Boolean {
    if (this == null) return true
    val at = observed?.observed_at ?: return true
    val old = runCatching { Instant.parse(at).plusSeconds(STALE_AFTER_SECONDS).isBefore(now) }.getOrDefault(true)
    return outdated || stale || old
}

internal fun BacklightStatus.label(selection: BacklightSelection?): String =
    when (selection) {
        null -> "None"
        BacklightSelection.Off -> "Off"
        is BacklightSelection.TvSync -> "TV Sync" + (selection.brightness?.let { " at $it%" } ?: " at saved brightness")
        is BacklightSelection.Color -> "RGB ${selection.rgb.red}, ${selection.rgb.green}, ${selection.rgb.blue} at ${selection.brightness}%"
        is BacklightSelection.Effect -> "${effects.find { it.id == selection.effect }?.name ?: selection.effect} at ${selection.brightness}%"
    }

@Composable
private fun BacklightFacts(status: BacklightStatus, outdated: Boolean, old: Boolean) {
    val observation = status.observed
    val observed = observation?.let { "${if (it.power) "On" else "Off"} · ${it.mode} · ${it.brightness}%" } ?: "Unknown"
    val connection = status.reachability + if (outdated) " (last fetched; refresh needed)" else ""
    val next = status.override_expires_at?.let { "until $it" } ?: "until another selection"
    val bedtime = status.bedtime
    HorizontalDivider(color = Palette.Line)
    FactRow("Intended", status.label(status.intended), Palette.Sun)
    FactRow("Last acknowledged", status.label(status.acknowledged))
    FactRow("Last observed", observed, if (old) Palette.Muted else Palette.Ink)
    FactRow("Observation", if (old) "Stale / unknown" else "Fresh", if (old) Palette.Sun else Palette.Mint)
    observation?.let { FactRow("Observed at", it.observed_at) }
    Text("Readback cannot confirm exact RGB or effect.", style = Type.Small, color = Palette.Faint)
    HorizontalDivider(color = Palette.Line)
    FactRow("Backlight connection", connection, if (status.reachability == "reachable") Palette.Ink else Palette.Alarm)
    FactRow("Server command", "${status.command} · Recovery: ${status.recovery}")
    if (status.control_source == "manual") FactRow("Manual override", next) else FactRow("Control", "Automatic")
    FactRow("Server bedtime", "${if (bedtime.enabled) "enabled" else "disabled"} · ${bedtime.start}–${bedtime.end} Europe/Copenhagen")
    status.next_transition?.let { FactRow("Next server transition", it) }
    if (status.setup != "ready") {
        Text(
            "TV Sync profile incomplete. The server may require capture/recovery before selecting a mode.",
            style = Type.Caption,
            color = Palette.Alarm,
        )
    }
}

@Composable
private fun FactRow(label: String, value: String, color: Color = Palette.Ink) {
    Row(
        Modifier.fillMaxWidth().semantics(mergeDescendants = true) { contentDescription = "$label: $value" },
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(label, style = Type.Small, color = Palette.Muted, modifier = Modifier.weight(0.85f))
        Text(value, style = Type.Caption, color = color, modifier = Modifier.weight(1.3f))
    }
}
