package com.patrickhaahr.openhome.ui.workout

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.patrickhaahr.openhome.fitness.ActiveWorkout
import com.patrickhaahr.openhome.ui.FieldShape
import com.patrickhaahr.openhome.ui.FormField
import com.patrickhaahr.openhome.ui.NavigateBack
import com.patrickhaahr.openhome.ui.ProblemText
import com.patrickhaahr.openhome.ui.ScreenMargin
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphIcon
import com.patrickhaahr.openhome.ui.design.GlyphKey
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.design.MarkDot
import com.patrickhaahr.openhome.ui.design.key
import com.patrickhaahr.openhome.ui.formatDay
import com.patrickhaahr.openhome.ui.formatShortDay
import com.patrickhaahr.openhome.ui.pluralize
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type

@Composable
internal fun SessionBar(
    workout: ActiveWorkout,
    saveState: SaveState,
    onDiscard: () -> Unit,
    onFinish: () -> Unit,
) {
    Row(
        Modifier.fillMaxWidth().padding(start = 4.dp, end = ScreenMargin, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        NavigateBack()
        Column(Modifier.weight(1f)) {
            Text("Active Workout", style = Type.Name, color = Palette.Ink, modifier = Modifier.semantics { heading() })
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                val (text, color) = when (saveState) {
                    SaveState.SAVING -> "Saving on device" to Palette.Sun
                    SaveState.SAVED -> "Saved on device" to Palette.Mint
                    SaveState.FAILED -> "Save failed" to Palette.Alarm
                }
                MarkDot(color, size = 6.dp)
                Text(text, style = Type.Small, color = Palette.Muted)
            }
        }
        GlyphKey(Glyph.Trash, "Discard Workout", onDiscard, tone = KeyTone.Quiet, size = 48.dp)
        ActionButton(
            Glyph.Flag, "Finish Workout", onFinish,
            label = "Finish", compact = true,
            tone = if (workout.hasOnlyConfirmedSets()) KeyTone.Sun else KeyTone.Raised,
        )
    }
    if (saveState == SaveState.FAILED) {
        ProblemText("Couldn't save on device. Your last change may be lost.", Modifier.padding(horizontal = ScreenMargin))
    }
}

@Composable
internal fun SessionDetails(workout: ActiveWorkout, viewModel: ActiveWorkoutViewModel, onChooseDate: () -> Unit) {
    var name by rememberSaveable { mutableStateOf(workout.name) }
    var notes by rememberSaveable { mutableStateOf(workout.notes) }
    var editing by rememberSaveable { mutableStateOf(false) }
    val editLabel = when {
        editing -> "Done"
        name.isNotBlank() -> name
        notes.isNotBlank() -> "Edit notes"
        else -> "Add name or notes"
    }
    Column(
        Modifier.fillMaxWidth().padding(horizontal = ScreenMargin),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ActionButton(
                Glyph.Calendar, formatDay(workout.date), onChooseDate,
                tone = KeyTone.Panel, label = formatShortDay(workout.date), compact = true,
            )
            Row(
                Modifier
                    .weight(1f)
                    .heightIn(min = 48.dp)
                    .key(editLabel, { editing = !editing }, shape = FieldShape)
                    .background(if (editing) Palette.Glow else Palette.Panel)
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                GlyphIcon(if (editing) Glyph.Check else Glyph.Pencil, tint = Palette.Sun, size = 17.dp)
                Text(editLabel, style = Type.Label, color = Palette.Ink, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
        }
        if (editing) {
            FormField(
                value = name,
                onValueChange = {
                    name = it
                    viewModel.setName(it)
                },
                label = "Name (optional)",
                glyph = Glyph.Pencil,
            )
            FormField(
                value = notes,
                onValueChange = {
                    notes = it
                    viewModel.setNotes(it)
                },
                label = "Notes (optional)",
                glyph = Glyph.Note,
                singleLine = false,
            )
        }
    }
}

@Composable
internal fun FinishReview(workout: ActiveWorkout, onReturn: () -> Unit, onOmitAndFinish: () -> Unit) {
    val confirmed = workout.entries.sumOf { entry -> entry.sets.count { it.completed } }
    KeyDialog(
        onDismiss = onReturn,
        title = if (confirmed == 0) "No confirmed Sets" else "Finish with unchecked Sets?",
        message =
            if (confirmed == 0) {
                "Check at least one performed Set to finish this Workout."
            } else {
                "${pluralize(confirmed, "confirmed Set")} will be recorded. These will be left out:"
            },
        glyph = Glyph.Flag,
        confirm = {
            if (confirmed > 0) ActionButton(Glyph.Flag, "Omit and finish", onOmitAndFinish, compact = true)
        },
        dismiss = { ActionButton(null, "Return to logging", onReturn, tone = KeyTone.Quiet, compact = true) },
    ) {
        if (confirmed > 0) {
            workout.entries.forEach { entry ->
                val unchecked = entry.sets.count { !it.completed }
                if (unchecked > 0) {
                    Text("${entry.exerciseName}: ${pluralize(unchecked, "unchecked Set")}", style = Type.Label, color = Palette.Sun)
                }
            }
        }
    }
}
