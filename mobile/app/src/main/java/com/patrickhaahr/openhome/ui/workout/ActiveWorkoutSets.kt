package com.patrickhaahr.openhome.ui.workout

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.patrickhaahr.openhome.fitness.ActiveEntry
import com.patrickhaahr.openhome.fitness.ActiveSet
import com.patrickhaahr.openhome.fitness.PreviousPerformance
import com.patrickhaahr.openhome.fitness.REST_STEP_SECONDS
import com.patrickhaahr.openhome.fitness.WorkoutSet
import com.patrickhaahr.openhome.ui.FieldShape
import com.patrickhaahr.openhome.ui.ScreenMargin
import com.patrickhaahr.openhome.ui.Toggle
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.FigureKey
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphIcon
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.design.pressable
import com.patrickhaahr.openhome.ui.formatDay
import com.patrickhaahr.openhome.ui.formatShortDay
import com.patrickhaahr.openhome.ui.plainNumber
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type

private enum class Removal { EXERCISE, LAST_SET }

@Composable
internal fun ExerciseFocus(
    entry: ActiveEntry,
    previousPerformance: PreviousPerformance?,
    refusedSets: Set<Long>,
    viewModel: ActiveWorkoutViewModel,
) {
    val name = entry.exerciseName
    var pending by rememberSaveable(entry.id) { mutableStateOf<Removal?>(null) }
    fun remove(target: Removal) {
        when (target) {
            Removal.EXERCISE -> viewModel.removeEntry(entry.id)
            Removal.LAST_SET -> viewModel.removeLastSet(entry.id)
        }
    }

    pending?.let { target ->
        val exercise = target == Removal.EXERCISE
        ConfirmDiscard(
            title = if (exercise) "Remove $name?" else "Remove the last set?",
            message = if (exercise) "This removes all sets of $name from this Workout." else "You marked this set of $name as performed.",
            confirm = if (exercise) "Remove exercise" else "Remove set",
            onDismiss = { pending = null },
            onConfirm = { remove(target) },
        )
    }
    val selectedMeasure = entry.sets.map { it.draft.measure }.distinct().singleOrNull()
    Column(Modifier.fillMaxWidth().padding(horizontal = ScreenMargin), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Column(Modifier.weight(1f)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    GlyphIcon(categoryGlyph(entry.exerciseCategory), tint = Palette.Lilac, size = 17.dp)
                    Text(
                        categoryLabel(entry.exerciseCategory),
                        style = Type.Small,
                        color = Palette.Lilac,
                        modifier = Modifier.semantics { contentDescription = entry.exerciseCategory },
                    )
                }
                Text(name, style = Type.Title, color = Palette.Ink, modifier = Modifier.semantics { heading() })
            }
            ActionButton(
                null, "Remove $name",
                { if (entry.sets.any { it.completed }) pending = Removal.EXERCISE else remove(Removal.EXERCISE) },
                tone = KeyTone.Quiet, label = "Remove", compact = true,
            )
        }
        previousPerformance?.takeIf { it.exerciseId == entry.exerciseId }?.let { PreviousPerformanceStrip(it) }
        MeasureSwitch(selectedMeasure, name) { viewModel.setMeasure(entry.id, it) }
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            entry.sets.forEach { set ->
                key(set.id) {
                    SetEditor(
                        exercise = name,
                        number = set.number,
                        draft = set.draft,
                        showMissing = set.id in refusedSets,
                        completed = set.completed,
                        onEdit = { field, text -> viewModel.editSet(set.id, field, text) },
                    ) { ConfirmSet(set, "$name set ${set.number} performed") { viewModel.setCompleted(set.id, it) } }
                }
            }
        }
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (entry.sets.size > 1) {
                ActionButton(
                    Glyph.Minus, "Remove last set of $name",
                    { if (entry.sets.last().completed) pending = Removal.LAST_SET else remove(Removal.LAST_SET) },
                    tone = KeyTone.Panel, label = "Set", compact = true,
                )
            }
            ActionButton(
                Glyph.Copy, "Repeat last set of $name", { viewModel.repeatLastSet(entry.id) },
                Modifier.weight(1f), tone = KeyTone.Panel, label = "Repeat", compact = true,
            )
            ActionButton(
                Glyph.Plus, "Add set to $name", { viewModel.addSet(entry.id) },
                Modifier.weight(1f), tone = KeyTone.Raised, label = "Add set", compact = true,
            )
        }
        RestPreferenceRow(entry, viewModel)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PreviousPerformanceStrip(previous: PreviousPerformance) {
    FlowRow(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(
            "Last time · ${formatShortDay(previous.date)}",
            style = Type.Label,
            color = Palette.Muted,
            modifier = Modifier.semantics { contentDescription = "Last time · ${formatDay(previous.date)}" },
        )
        previous.sets.forEachIndexed { index, set ->
            val summary =
                listOfNotNull(
                    "Set ${index + 1}: ${describePerformance(set)}",
                    set.rpe?.let { "RPE $it" },
                ).joinToString(separator = " · ")
            Text(
                shortPerformance(set),
                style = Type.Label,
                color = Palette.Ink,
                modifier = Modifier.semantics { contentDescription = summary },
            )
        }
    }
}

private fun shortPerformance(set: WorkoutSet): String =
    listOfNotNull(
        set.reps?.let { "$it×" },
        set.durationSeconds?.let { "${it}s" },
        set.addedWeightKg?.let { "+${plainNumber(it)} kg" },
        set.rpe?.let { "RPE $it" },
    ).joinToString(" ")

@Composable
private fun ConfirmSet(set: ActiveSet, label: String, onChange: (Boolean) -> Unit) {
    val source = remember { MutableInteractionSource() }
    val haptics = LocalHapticFeedback.current
    Box(
        Modifier
            .size(48.dp)
            .pressable(source)
            .clip(CircleShape)
            .toggleable(
                value = set.completed,
                interactionSource = source,
                indication = LocalIndication.current,
                role = Role.Checkbox,
                onValueChange = {
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    onChange(it)
                },
            ).semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        if (set.completed) {
            Box(Modifier.size(34.dp).background(Palette.Mint, CircleShape), contentAlignment = Alignment.Center) {
                GlyphIcon(Glyph.Check, tint = Palette.Ground, size = 22.dp)
            }
        } else {
            Box(Modifier.size(30.dp).border(2.dp, Palette.Faint, CircleShape))
        }
    }
}

@Composable
private fun RestPreferenceRow(entry: ActiveEntry, viewModel: ActiveWorkoutViewModel) {
    val title = if (entry.rest.enabled) "Rest ${formatRest(entry.rest.seconds)}" else "Rest off"
    Row(
        Modifier.fillMaxWidth().background(Palette.Panel, FieldShape).padding(8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(title, style = Type.Name, color = Palette.Ink, modifier = Modifier.weight(1f).padding(start = 4.dp))
        if (entry.rest.enabled) {
            FigureKey("−15", "Less rest for ${entry.exerciseName}", { viewModel.adjustRest(entry.exerciseId, -REST_STEP_SECONDS) }, size = 48.dp)
            FigureKey("+15", "More rest for ${entry.exerciseName}", { viewModel.adjustRest(entry.exerciseId, REST_STEP_SECONDS) }, size = 48.dp)
        }
        Toggle(
            checked = entry.rest.enabled,
            onCheckedChange = { viewModel.setRestEnabled(entry.exerciseId, it) },
            description = "Rest timer for ${entry.exerciseName}",
        )
    }
}
