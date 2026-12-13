package com.patrickhaahr.openhome.ui.home

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.patrickhaahr.openhome.api.LightCommand
import com.patrickhaahr.openhome.ui.FieldShape
import com.patrickhaahr.openhome.ui.Panel
import com.patrickhaahr.openhome.ui.ProblemTag
import com.patrickhaahr.openhome.ui.RootHeader
import com.patrickhaahr.openhome.ui.ScreenMargin
import com.patrickhaahr.openhome.ui.SectionTitle
import com.patrickhaahr.openhome.ui.appViewModel
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.CommandHalo
import com.patrickhaahr.openhome.ui.design.CommandPhase
import com.patrickhaahr.openhome.ui.design.CommandTracker
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphIcon
import com.patrickhaahr.openhome.ui.design.GlyphKey
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.design.key
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type

@Composable
fun HomeScreen(onOpenProfile: () -> Unit, onOpenRemote: () -> Unit, onOpenBacklight: () -> Unit) {
    val tv: TvViewModel = appViewModel { TvViewModel(it.setup, it.homeHttpClient) }
    val tvState by tv.state.collectAsStateWithLifecycle()
    val household: SpeakerLightsViewModel = appViewModel { SpeakerLightsViewModel(it.setup, it.homeHttpClient) }
    val speaker by household.speaker.collectAsStateWithLifecycle()
    val lights by household.lights.collectAsStateWithLifecycle()
    LaunchedEffect(tv) { tv.refresh() }
    LaunchedEffect(household) { household.refreshSpeaker() }
    Column(Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState())) {
        RootHeader("Home controls", onOpenProfile)
        Column(
            Modifier.padding(horizontal = ScreenMargin).padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            LightsPanel(lights, household::sendLight)
            RemotePanel(
                name = "TV",
                commands = tvState.commands,
                feedback = tvState.feedback,
                refresh = tv::refresh,
                send = tv::send,
                onOpenRemote = onOpenRemote,
            )
            RemotePanel(
                name = "Speaker",
                commands = speaker.commands,
                feedback = speaker.feedback,
                refresh = household::refreshSpeaker,
                send = household::sendSpeaker,
            )
            BacklightSection(onOpenAdvanced = onOpenBacklight)
        }
    }
}

@Composable
private fun LightsPanel(feedback: CommandFeedback, send: (LightCommand) -> Unit) {
    val tracker = remember { CommandTracker() }
    Panel(Modifier.fillMaxWidth(), padding = 14.dp, arrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Column(Modifier.weight(1.6f)) {
                SectionTitle(
                    "Lights", Glyph.BulbLit,
                    subtitle = { CommandNote("Lights power: unobserved", "Availability is checked when you send a command.") },
                )
            }
            LightCommand.entries.forEach { command ->
                val on = command == LightCommand.On
                CommandTile(
                    label = command.label,
                    description = "Lights ${command.label}",
                    glyph = if (on) Glyph.BulbLit else Glyph.Bulb,
                    feedback = feedback,
                    tracker = tracker,
                    modifier = Modifier.weight(1f),
                    onClick = { send(command) },
                )
            }
        }
        CommandResult(feedback)
    }
}

@Composable
private fun CommandNote(description: String, help: String = "Unavailable commands stay disabled.") {
    Box(Modifier.semantics { contentDescription = help }) {
        Text(
            "Send only",
            style = Type.Small,
            color = Palette.Muted,
            modifier = Modifier.semantics { contentDescription = description },
        )
    }
}

internal data class RemoteButton(val command: String, val label: String, val glyph: Glyph)
internal val Power = RemoteButton("power", "Power", Glyph.Power)
internal val Input = RemoteButton("input", "Input", Glyph.Input)
internal val Mute = RemoteButton("mute", "Mute", Glyph.Mute)
internal val VolumeDown = RemoteButton("volume-down", "Volume −", Glyph.Minus)
internal val VolumeUp = RemoteButton("volume-up", "Volume +", Glyph.Plus)
private val TvKeys = listOf(Power, Input, Mute)
private val SpeakerKeys = listOf(Mute, RemoteButton("bluetooth", "Bluetooth", Glyph.Bluetooth), RemoteButton("optical", "Optical", Glyph.Optical))

@Composable
private fun RemotePanel(
    name: String,
    commands: Set<String>,
    feedback: CommandFeedback,
    refresh: () -> Unit,
    send: (String, String) -> Unit,
    onOpenRemote: (() -> Unit)? = null,
) {
    val tracker = remember { CommandTracker() }
    val tv = onOpenRemote != null
    val accent = if (tv) Palette.Mint else Palette.Lilac

    @Composable
    fun key(button: RemoteButton, modifier: Modifier = Modifier, compact: Boolean = false) {
        CommandTile(
            button.label, "$name ${button.label}", button.glyph, feedback, tracker, modifier,
            available = button.command in commands,
            compact = compact,
            tint = if (compact) accent else Palette.Ink,
            onClick = { send(button.command, button.label) },
        )
    }

    Panel(Modifier.fillMaxWidth(), padding = 14.dp, arrangement = Arrangement.spacedBy(10.dp)) {
        SectionTitle(
            name, if (tv) Glyph.Tv else Glyph.Speaker, accent,
            subtitle = { CommandNote(if (tv) "TV power: unobserved" else "Speaker input and volume: unobserved") },
        ) {
            GlyphKey(Glyph.Refresh, "Refresh $name controls", refresh, tone = KeyTone.Quiet, size = 48.dp, enabled = !feedback.busy)
            if (onOpenRemote != null) {
                ActionButton(Glyph.Remote, "Full TV remote", onOpenRemote, tone = KeyTone.Raised, label = "Remote", compact = true)
            } else {
                key(Power, compact = true)
            }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (button in if (tv) TvKeys else SpeakerKeys) key(button, Modifier.weight(1f))
        }
        CommandResult(feedback, name)
        Row(
            Modifier.fillMaxWidth().background(Palette.Raised, FieldShape),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            key(VolumeDown, Modifier.weight(1f), compact = true)
            Text("Volume", style = Type.Label, color = Palette.Muted, textAlign = TextAlign.Center)
            key(VolumeUp, Modifier.weight(1f), compact = true)
        }
    }
}

@Composable
internal fun CommandTile(
    label: String,
    description: String,
    glyph: Glyph,
    feedback: CommandFeedback,
    tracker: CommandTracker,
    modifier: Modifier = Modifier,
    available: Boolean = true,
    compact: Boolean = false,
    tint: Color = Palette.Ink,
    onClick: () -> Unit,
) {
    val ink = if (available) tint else Palette.Faint.copy(alpha = 0.45f)
    val press = {
        tracker.press(description)
        onClick()
    }
    Column(
        modifier
            .heightIn(min = 48.dp)
            .key(description, press, enabled = !feedback.busy && available, shape = FieldShape)
            .background(Palette.Raised)
            .padding(vertical = if (compact) 4.dp else 7.dp, horizontal = if (compact) 6.dp else 2.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        CommandHalo(tracker.phaseOf(description, feedback), tracker.pulse, Modifier.size(36.dp)) {
            GlyphIcon(glyph, tint = ink, size = 23.dp)
        }
        if (!compact) {
            Text(label, style = Type.Label, color = ink, textAlign = TextAlign.Center, modifier = Modifier.clearAndSetSemantics {})
        }
    }
}

internal fun CommandTracker.phaseOf(id: String, feedback: CommandFeedback): CommandPhase =
    phase(id, feedback.busy, feedback is CommandFeedback.Acknowledged, feedback is CommandFeedback.Failed)

@Composable
internal fun CommandResult(feedback: CommandFeedback, name: String = "") {
    val message = if (feedback == CommandFeedback.Loading) "Loading $name controls…" else feedback.message
    feedback.problem?.let { ProblemTag(it) }
    if (message != null) {
        Text(
            text = message,
            style = Type.Caption,
            color = if (feedback is CommandFeedback.Acknowledged) Palette.Mint else Palette.Muted,
            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
        )
    }
}
