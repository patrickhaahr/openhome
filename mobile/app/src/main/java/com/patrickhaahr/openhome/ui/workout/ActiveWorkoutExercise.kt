package com.patrickhaahr.openhome.ui.workout

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.patrickhaahr.openhome.fitness.ActiveEntry
import com.patrickhaahr.openhome.storage.SetMeasure
import com.patrickhaahr.openhome.ui.FieldShape
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.Choice
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphIcon
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.design.key
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ExerciseRail(
    entries: List<ActiveEntry>,
    current: ActiveEntry,
    onGoTo: (Long) -> Unit,
    onAddExercise: () -> Unit,
    modifier: Modifier = Modifier,
) {
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val columns = (maxWidth / (102.dp * LocalDensity.current.fontScale)).toInt().coerceIn(2, 4)
        FlowRow(
            modifier = Modifier.fillMaxWidth(),
            maxItemsInEachRow = columns,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            entries.forEach { entry ->
                val confirmed = entry.sets.count { it.completed }
                val isCurrent = entry.id == current.id
                val complete = entry.sets.isNotEmpty() && confirmed == entry.sets.size
                val ink = when {
                    isCurrent -> Palette.Sun
                    complete -> Palette.Mint
                    else -> Palette.Muted
                }
                Column(
                    Modifier
                        .weight(1f)
                        .heightIn(min = 56.dp)
                        .key("Go to ${entry.exerciseName}", { onGoTo(entry.id) }, shape = FieldShape)
                        .background(if (isCurrent) Palette.Glow else Palette.Panel)
                        .then(if (isCurrent) Modifier.border(1.dp, ink, FieldShape) else Modifier)
                        .semantics {
                            val progress = "$confirmed of ${entry.sets.size} Sets confirmed"
                            stateDescription = if (isCurrent) "Current, $progress" else progress
                        }.padding(horizontal = 10.dp, vertical = 7.dp),
                    verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
                ) {
                    Text(entry.exerciseName, style = Type.Label, color = ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        if (complete) GlyphIcon(Glyph.Check, tint = Palette.Mint, size = 14.dp)
                        Text(
                            "$confirmed / ${entry.sets.size}",
                            style = Type.Small,
                            color = ink,
                            modifier = Modifier.semantics { contentDescription = "${entry.exerciseName} $confirmed/${entry.sets.size}" },
                        )
                    }
                }
            }
            ActionButton(
                Glyph.Plus, "Add Exercise", onAddExercise,
                Modifier.weight(1f).heightIn(min = 56.dp),
                tone = KeyTone.Raised, label = "Add", compact = true,
            )
        }
    }
}

@Composable
internal fun MeasureSwitch(selected: SetMeasure?, exerciseName: String, onSelect: (SetMeasure) -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        Choice("Reps", selected == SetMeasure.REPS, { onSelect(SetMeasure.REPS) }, description = "Log $exerciseName as Reps")
        Choice("Hold", selected == SetMeasure.HOLD, { onSelect(SetMeasure.HOLD) }, description = "Log $exerciseName as Hold")
    }
}
