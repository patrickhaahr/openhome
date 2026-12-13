package com.patrickhaahr.openhome.ui.workout

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.patrickhaahr.openhome.fitness.SetCheck
import com.patrickhaahr.openhome.fitness.SetDraft
import com.patrickhaahr.openhome.fitness.SetField
import com.patrickhaahr.openhome.storage.SetMeasure
import com.patrickhaahr.openhome.ui.CompactValueField
import com.patrickhaahr.openhome.ui.ProblemText
import com.patrickhaahr.openhome.ui.design.Motion
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type

private val RowShape = RoundedCornerShape(17.dp)

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun SetEditor(
    exercise: String,
    number: Long,
    draft: SetDraft,
    showMissing: Boolean,
    onEdit: (SetField, String) -> Unit,
    completed: Boolean = false,
    action: @Composable () -> Unit,
) {
    val label = "$exercise set $number"
    val problem = draft.check() as? SetCheck.Problem
    val fill by animateColorAsState(if (completed) Palette.Pine else Palette.Panel, tween(Motion.QUICK), label = "performed")
    val fieldCount = if (draft.measure == SetMeasure.REPS_AND_HOLD) 4 else 3

    @Composable
    fun field(kind: SetField, value: String, description: String, unit: String, modifier: Modifier) {
        var text by rememberSaveable(kind) { mutableStateOf(value) }
        CompactValueField(
            text,
            {
                text = it
                onEdit(kind, it)
            },
            "$label $description",
            unit,
            if (kind == SetField.ADDED_WEIGHT) KeyboardType.Decimal else KeyboardType.Number,
            completed,
            modifier,
        )
    }

    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth().background(fill, RowShape).padding(6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text(
                number.toString(),
                style = Type.Label,
                color = if (completed) Palette.Mint else Palette.Muted,
                textAlign = TextAlign.Center,
                modifier = Modifier.widthIn(min = 20.dp),
            )
            BoxWithConstraints(Modifier.weight(1f)) {
                val rowWidth = 60.dp * fieldCount * LocalDensity.current.fontScale
                FlowRow(
                    modifier = Modifier.fillMaxWidth(),
                    maxItemsInEachRow = if (maxWidth < rowWidth) 2 else fieldCount,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                    verticalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    if (draft.measure.usesReps) field(SetField.REPS, draft.reps, "reps", "Reps", Modifier.weight(1f))
                    if (draft.measure.usesSeconds) field(SetField.DURATION, draft.durationSeconds, "seconds", "Sec", Modifier.weight(1f))
                    field(SetField.ADDED_WEIGHT, draft.addedWeightKg, "added kg", "+ kg", Modifier.weight(1.25f))
                    field(SetField.RPE, draft.rpe, "RPE", "RPE", Modifier.weight(0.9f))
                }
            }
            action()
        }
        if (problem != null && (!problem.isMissingValue || showMissing)) {
            ProblemText(problem.message, Modifier.padding(start = 8.dp, bottom = 4.dp))
        }
    }
}
