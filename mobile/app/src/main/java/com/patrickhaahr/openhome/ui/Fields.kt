package com.patrickhaahr.openhome.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphIcon
import com.patrickhaahr.openhome.ui.design.key
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type

@Composable
fun FormField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    glyph: Glyph? = null,
    unit: String? = null,
    hint: String? = null,
    problem: String? = null,
    enabled: Boolean = true,
    singleLine: Boolean = true,
    capitalization: KeyboardCapitalization = KeyboardCapitalization.Sentences,
    keyboardType: KeyboardType = KeyboardType.Text,
    imeAction: ImeAction = ImeAction.Next,
    autoCorrect: Boolean = true,
    onDone: (() -> Unit)? = null,
    visualTransformation: VisualTransformation = VisualTransformation.None,
    well: Color = Palette.Panel,
    caption: String = label,
    trailing: @Composable () -> Unit = {},
) {
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    val edge = when {
        problem != null -> Palette.Alarm
        focused -> Palette.Sun
        else -> Palette.Line
    }
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            singleLine = singleLine,
            enabled = enabled,
            textStyle = Type.Body.copy(color = if (enabled) Palette.Ink else Palette.Muted),
            interactionSource = source,
            cursorBrush = SolidColor(Palette.Sun),
            visualTransformation = visualTransformation,
            keyboardOptions =
                KeyboardOptions(
                    capitalization = capitalization,
                    autoCorrectEnabled = autoCorrect,
                    keyboardType = keyboardType,
                    imeAction = imeAction,
                ),
            keyboardActions = KeyboardActions(onDone = onDone?.let { done -> { done() } }),
            modifier = Modifier.fillMaxWidth(),
            decorationBox = { inner ->
                Row(
                    modifier =
                        Modifier
                            .fillMaxWidth()
                            .heightIn(min = 64.dp)
                            .background(if (problem != null) Palette.AlarmDeep else well, FieldShape)
                            .border(if (focused) 1.5.dp else 1.dp, edge, FieldShape)
                            .padding(start = 14.dp, end = if (unit != null) 14.dp else 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (glyph != null) GlyphIcon(glyph, tint = if (focused || problem != null) edge else Palette.Muted, size = 21.dp)
                    Column(Modifier.weight(1f).padding(vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(
                            caption,
                            style = Type.Small,
                            color = if (focused || problem != null) edge else Palette.Muted,
                            modifier = Modifier.clearAndSetSemantics {},
                        )
                        Box(
                            Modifier.fillMaxWidth().semantics { contentDescription = label },
                            contentAlignment = Alignment.CenterStart,
                        ) {
                            if (value.isEmpty() && hint != null) {
                                Text(hint, style = Type.Body, color = Palette.Faint, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            }
                            inner()
                        }
                    }
                    if (unit != null) Text(unit, style = Type.Label, color = Palette.Muted)
                    trailing()
                }
            },
        )
        problem?.let { ProblemText(it) }
    }
}

@Composable
fun DateField(date: String?, onClick: () -> Unit, modifier: Modifier = Modifier, label: String = "Date") {
    val shown = date?.let(::formatDay) ?: "Choose birth date"
    Row(
        modifier
            .heightIn(min = 64.dp)
            .key(shown, onClick, shape = FieldShape, depth = 0.98f)
            .background(Palette.Panel)
            .border(1.dp, Palette.Line, FieldShape)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphIcon(Glyph.Calendar, tint = Palette.Muted, size = 21.dp)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(label, style = Type.Small, color = Palette.Muted)
            Text(shown, style = Type.Body, color = if (date == null) Palette.Faint else Palette.Ink)
        }
        GlyphIcon(Glyph.Down, tint = Palette.Muted, size = 18.dp)
    }
}

private val CellShape = RoundedCornerShape(11.dp)

@Composable
internal fun CompactValueField(
    value: String,
    onValueChange: (String) -> Unit,
    description: String,
    unit: String,
    keyboard: KeyboardType,
    highlighted: Boolean,
    modifier: Modifier = Modifier,
) {
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    val edge = if (highlighted) Palette.Mint else Palette.Sun
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        singleLine = true,
        interactionSource = source,
        textStyle = Type.Figure.copy(color = Palette.Ink, textAlign = TextAlign.Center),
        cursorBrush = SolidColor(edge),
        keyboardOptions = KeyboardOptions(keyboardType = keyboard),
        modifier =
            modifier
                .heightIn(min = 58.dp)
                .background(if (highlighted) Palette.Mint.copy(alpha = 0.1f) else Palette.Raised, CellShape)
                .then(if (focused) Modifier.border(1.5.dp, edge, CellShape) else Modifier),
        decorationBox = { inner ->
            Column(
                Modifier.fillMaxWidth().padding(horizontal = 3.dp, vertical = 6.dp).semantics { contentDescription = description },
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Text(
                    unit,
                    style = Type.Small,
                    color = if (highlighted || focused) edge else Palette.Muted,
                    modifier = Modifier.clearAndSetSemantics {},
                )
                Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                    if (value.isEmpty() && !focused) {
                        Text("–", style = Type.Figure, color = Palette.Faint, modifier = Modifier.clearAndSetSemantics {})
                    }
                    inner()
                }
            }
        },
    )
}

@Composable
internal fun Toggle(
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    description: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    Switch(
        checked = checked,
        onCheckedChange = onCheckedChange,
        enabled = enabled,
        colors =
            SwitchDefaults.colors(
                checkedTrackColor = Palette.Mint,
                checkedThumbColor = Palette.Ground,
                uncheckedTrackColor = Palette.Raised,
                uncheckedThumbColor = Palette.Muted,
                uncheckedBorderColor = Palette.Faint,
            ),
        modifier = modifier.semantics { contentDescription = description },
    )
}
