package com.patrickhaahr.openhome.ui.home

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.patrickhaahr.openhome.ui.FieldShape
import com.patrickhaahr.openhome.ui.Panel
import com.patrickhaahr.openhome.ui.ScreenHeader
import com.patrickhaahr.openhome.ui.ScreenMargin
import com.patrickhaahr.openhome.ui.appViewModel
import com.patrickhaahr.openhome.ui.design.CommandTracker
import com.patrickhaahr.openhome.ui.design.FigureKey
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphKey
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type

private val TopKeys = listOf(Power, Input, Mute, RemoteButton("settings", "Settings", Glyph.Sliders))
private val NavigationKeys = listOf(
    RemoteButton("back", "Back", Glyph.Back),
    RemoteButton("home", "TV Home", Glyph.House),
    RemoteButton("guide", "Guide", Glyph.Guide),
    RemoteButton("info", "Info", Glyph.Info),
)

@Composable
fun TvRemoteScreen() {
    val model: TvViewModel = appViewModel { TvViewModel(it.setup, it.homeHttpClient) }
    val state by model.state.collectAsStateWithLifecycle()
    val tracker = remember { CommandTracker() }
    val feedback = state.feedback
    LaunchedEffect(model) { model.refresh() }

    @Composable
    fun key(button: RemoteButton, modifier: Modifier = Modifier, size: Dp = 54.dp, tone: KeyTone = KeyTone.Raised) {
        val available = button.command in state.commands
        val description = "TV ${button.label}"
        GlyphKey(
            button.glyph, description,
            {
                tracker.press(description)
                model.send(button.command, button.label)
            },
            modifier = modifier, tone = tone, size = size,
            enabled = available && !feedback.busy, dimmed = !available,
            phase = tracker.phaseOf(description, feedback), pulse = tracker.pulse,
        )
    }

    @Composable
    fun number(command: String, modifier: Modifier, label: String = command, size: Dp = 54.dp, tone: KeyTone = KeyTone.Raised) {
        val available = command in state.commands
        val description = "TV $label"
        FigureKey(
            label, description,
            {
                tracker.press(description)
                model.send(command, label)
            },
            modifier = modifier, tone = tone, size = size,
            enabled = available && !feedback.busy, dimmed = !available,
            phase = tracker.phaseOf(description, feedback), pulse = tracker.pulse,
        )
    }

    Column(Modifier.fillMaxSize()) {
        Column(Modifier.semantics { contentDescription = "Unavailable commands stay disabled." }) {
            ScreenHeader("TV remote", subtitle = "TV power: unobserved") {
                GlyphKey(Glyph.Refresh, "Refresh TV controls", model::refresh, tone = KeyTone.Quiet, size = 48.dp, enabled = !feedback.busy)
            }
        }
        Column(Modifier.padding(horizontal = ScreenMargin)) { CommandResult(feedback, "TV") }
        Column(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = ScreenMargin).padding(top = 8.dp, bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                TopKeys.forEach { button ->
                    CommandTile(
                        button.label, "TV ${button.label}", button.glyph, feedback, tracker, Modifier.weight(1f),
                        available = button.command in state.commands,
                        tint = if (button == Power) Palette.Sun else Palette.Ink,
                    ) { model.send(button.command, button.label) }
                }
            }
            BoxWithConstraints(
                Modifier
                    .widthIn(max = 254.dp)
                    .fillMaxWidth()
                    .aspectRatio(1f)
                    .background(Brush.verticalGradient(listOf(Palette.Raised, Palette.Panel)), CircleShape)
                    .border(1.dp, Palette.Line, CircleShape)
                    .padding(8.dp),
                contentAlignment = Alignment.Center,
            ) {
                val diameter = maxWidth * 0.28f
                key(RemoteButton("up", "Up", Glyph.Up), Modifier.align(Alignment.TopCenter), diameter, KeyTone.Bare)
                key(RemoteButton("down", "Down", Glyph.Down), Modifier.align(Alignment.BottomCenter), diameter, KeyTone.Bare)
                key(RemoteButton("left", "Left", Glyph.Left), Modifier.align(Alignment.CenterStart), diameter, KeyTone.Bare)
                key(RemoteButton("right", "Right", Glyph.Right), Modifier.align(Alignment.CenterEnd), diameter, KeyTone.Bare)
                number("ok", Modifier, "OK", maxWidth * 0.37f, KeyTone.Sun)
            }
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Rocker("Vol", { key(VolumeUp, tone = KeyTone.Bare) }, { key(VolumeDown, tone = KeyTone.Bare) })
                Column(Modifier.weight(1f).padding(horizontal = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    NavigationKeys.chunked(2).forEach { pair ->
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            pair.forEach { button ->
                                CommandTile(
                                    button.label, "TV ${button.label}", button.glyph, feedback, tracker, Modifier.weight(1f),
                                    available = button.command in state.commands,
                                ) { model.send(button.command, button.label) }
                            }
                        }
                    }
                }
                Rocker(
                    "CH",
                    { key(RemoteButton("channel-up", "Channel +", Glyph.Up), tone = KeyTone.Bare) },
                    { key(RemoteButton("channel-down", "Channel −", Glyph.Down), tone = KeyTone.Bare) },
                )
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                for (port in 1..3) number("hdmi-$port", Modifier.weight(1f), "HDMI $port")
                key(RemoteButton("exit", "Exit", Glyph.Exit))
            }
            Panel(Modifier.fillMaxWidth(), arrangement = Arrangement.spacedBy(8.dp)) {
                for (row in (1..9).chunked(3)) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        row.forEach { number(it.toString(), Modifier.weight(1f)) }
                    }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
                    number("0", Modifier.fillMaxWidth(0.32f))
                }
            }
        }
    }
}

@Composable
private fun Rocker(label: String, up: @Composable () -> Unit, down: @Composable () -> Unit) {
    Column(
        Modifier.background(Palette.Panel, FieldShape).padding(5.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        up()
        Text(label, style = Type.Small, color = Palette.Muted)
        down()
    }
}
