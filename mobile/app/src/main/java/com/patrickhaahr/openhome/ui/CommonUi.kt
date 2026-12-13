package com.patrickhaahr.openhome.ui

import androidx.activity.compose.LocalOnBackPressedDispatcherOwner
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphIcon
import com.patrickhaahr.openhome.ui.design.GlyphKey
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.design.OpenHomeMark
import com.patrickhaahr.openhome.ui.design.key
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type

val ScreenMargin = 18.dp
val PanelShape = RoundedCornerShape(22.dp)
val FieldShape = RoundedCornerShape(14.dp)

@Composable
fun NavigateBack() {
    val dispatcher = LocalOnBackPressedDispatcherOwner.current?.onBackPressedDispatcher
    GlyphKey(Glyph.Previous, "Navigate back", { dispatcher?.onBackPressed() }, tone = KeyTone.Bare, size = 48.dp, glyphSize = 24.dp)
}

@Composable
fun RootHeader(title: String, onOpenProfile: () -> Unit, status: @Composable () -> Unit = {}) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = ScreenMargin, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        OpenHomeMark(Modifier.size(38.dp))
        Column(Modifier.weight(1f)) {
            Text(title, style = Type.Title, color = Palette.Ink, modifier = Modifier.semantics { heading() })
            status()
        }
        GlyphKey(Glyph.Person, "Open Profile", onOpenProfile, tone = KeyTone.Raised, size = 48.dp, glyphSize = 24.dp)
    }
}

@Composable
fun ScreenHeader(
    title: String,
    subtitle: String? = null,
    actions: @Composable RowScope.() -> Unit = {},
) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(start = 4.dp, end = ScreenMargin, top = 10.dp, bottom = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        NavigateBack()
        Column(Modifier.weight(1f)) {
            Text(title, style = Type.Figure, color = Palette.Ink, modifier = Modifier.semantics { heading() })
            subtitle?.let { Text(it, style = Type.Caption, color = Palette.Muted) }
        }
        actions()
    }
}

@Composable
fun SectionTitle(
    title: String,
    glyph: Glyph,
    tint: Color = Palette.Sun,
    subtitle: @Composable () -> Unit = {},
    actions: @Composable RowScope.() -> Unit = {},
) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        GlyphIcon(glyph, tint = tint, size = 22.dp)
        Column(Modifier.weight(1f)) {
            Text(title, style = Type.Name, color = Palette.Ink, modifier = Modifier.semantics { heading() })
            subtitle()
        }
        actions()
    }
}

@Composable
fun Panel(
    modifier: Modifier = Modifier,
    color: Color = Palette.Panel,
    padding: Dp = 16.dp,
    arrangement: Arrangement.Vertical = Arrangement.spacedBy(12.dp),
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        modifier.background(color, PanelShape).border(1.dp, Palette.Ink.copy(alpha = 0.06f), PanelShape).padding(padding),
        verticalArrangement = arrangement,
        content = content,
    )
}

@Composable
fun UnavailableScreen(title: String, message: String, glyph: Glyph) {
    Column(Modifier.fillMaxSize()) {
        Box(Modifier.padding(start = 4.dp, top = 10.dp)) { NavigateBack() }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.Center) {
            EmptyState(title, message, glyph)
        }
    }
}

@Composable
fun EmptyState(
    title: String,
    message: String,
    glyph: Glyph = Glyph.Barbell,
    isError: Boolean = false,
    action: @Composable () -> Unit = {},
) {
    Column(
        modifier = Modifier.fillMaxSize().padding(horizontal = 24.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(
            Modifier.size(60.dp).background(if (isError) Palette.AlarmDeep else Palette.Iris, CircleShape),
            contentAlignment = Alignment.Center,
        ) { GlyphIcon(glyph, tint = if (isError) Palette.Alarm else Palette.Lilac, size = 28.dp) }
        Text(title, style = Type.Figure, color = Palette.Ink, textAlign = TextAlign.Center, modifier = Modifier.semantics { heading() })
        Text(message, style = Type.Body, color = Palette.Muted, textAlign = TextAlign.Center)
        action()
    }
}

@Composable
fun ProblemTag(message: String, modifier: Modifier = Modifier) {
    var open by rememberSaveable(message) { mutableStateOf(false) }
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .key(if (open) "Hide details" else "Show details", { open = !open }, shape = FieldShape, depth = 0.99f)
            .background(Palette.AlarmDeep)
            .padding(horizontal = 12.dp, vertical = 10.dp)
            .semantics { liveRegion = LiveRegionMode.Polite },
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = if (open) Alignment.Top else Alignment.CenterVertically,
    ) {
        GlyphIcon(Glyph.Warn, tint = Palette.Alarm, size = 18.dp)
        Text(
            text = message,
            style = Type.Caption,
            color = Palette.Alarm,
            maxLines = if (open) Int.MAX_VALUE else 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).semantics { error(message) },
        )
        GlyphIcon(if (open) Glyph.Up else Glyph.Down, tint = Palette.Alarm, size = 18.dp)
    }
}

@Composable
fun ProblemText(message: String, modifier: Modifier = Modifier) {
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        GlyphIcon(Glyph.Warn, tint = Palette.Alarm, size = 16.dp, modifier = Modifier.padding(top = 2.dp))
        Text(
            text = message,
            style = Type.Caption,
            color = Palette.Alarm,
            modifier = Modifier.semantics { error(message) },
        )
    }
}
