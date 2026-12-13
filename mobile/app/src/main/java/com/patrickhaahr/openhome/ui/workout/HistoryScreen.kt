package com.patrickhaahr.openhome.ui.workout

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import com.patrickhaahr.openhome.fitness.FitnessRepository
import com.patrickhaahr.openhome.fitness.WorkoutSummary
import com.patrickhaahr.openhome.sync.FitnessSyncStatus
import com.patrickhaahr.openhome.sync.SyncStatus
import com.patrickhaahr.openhome.ui.EmptyState
import com.patrickhaahr.openhome.ui.FieldShape
import com.patrickhaahr.openhome.ui.ScreenHeader
import com.patrickhaahr.openhome.ui.ScreenMargin
import com.patrickhaahr.openhome.ui.appViewModel
import com.patrickhaahr.openhome.ui.dayOfMonth
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphIcon
import com.patrickhaahr.openhome.ui.design.key
import com.patrickhaahr.openhome.ui.formatDay
import com.patrickhaahr.openhome.ui.formatMonth
import com.patrickhaahr.openhome.ui.formatWeekday
import com.patrickhaahr.openhome.ui.pluralize
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn

private class HistoryRowModel(val workout: WorkoutSummary, val sync: SyncStatus)

private class HistoryViewModel(fitness: FitnessRepository, syncStatus: FitnessSyncStatus) : ViewModel() {
    val workouts: StateFlow<List<HistoryRowModel>?> =
        combine(fitness.observeHistory(), syncStatus.observe()) { workouts, snapshot ->
            workouts.map { HistoryRowModel(it, snapshot.workout(it.id)) }
        }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)
}

@Composable
fun HistoryRoute(onOpenWorkout: (Long) -> Unit) {
    val viewModel = appViewModel { HistoryViewModel(it.fitness, it.syncStatus) }
    val workouts by viewModel.workouts.collectAsStateWithLifecycle()
    val listState = rememberLazyListState()

    Column(Modifier.fillMaxSize()) {
        ScreenHeader(
            title = "History",
            subtitle = workouts?.let { "${pluralize(it.size, "Workout")} on this device" },
        )
        when (val rows = workouts) {
            null -> Unit
            emptyList<HistoryRowModel>() ->
                EmptyState(title = "No Workouts yet", message = "Workouts you log will appear here.", glyph = Glyph.Rewind)
            else ->
                LazyColumn(
                    state = listState,
                    contentPadding = PaddingValues(start = ScreenMargin, end = ScreenMargin, bottom = 16.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    itemsIndexed(rows, key = { _, row -> row.workout.id }) { index, row ->
                        val date = row.workout.date
                        if (index == 0 || date.take(7) != rows[index - 1].workout.date.take(7)) {
                            Text(
                                formatMonth(date),
                                style = Type.Name,
                                color = Palette.Sun,
                                modifier = Modifier.padding(top = if (index == 0) 4.dp else 16.dp, bottom = 6.dp).semantics { heading() },
                            )
                        }
                        HistoryRow(row, onClick = { onOpenWorkout(row.workout.id) })
                    }
                }
        }
    }
}

@Composable
private fun HistoryRow(row: HistoryRowModel, onClick: () -> Unit) {
    val workout = row.workout
    val date = formatDay(workout.date)
    val setCount = pluralize(workout.setCount, "Set")
    val summary = listOfNotNull(workout.exerciseNames, setCount).joinToString(" · ")
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .key("Open $date", onClick, shape = FieldShape, depth = 0.98f)
                .padding(vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(
            Modifier.width(54.dp).background(Palette.Panel, FieldShape).padding(vertical = 7.dp).semantics { contentDescription = date },
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(formatWeekday(workout.date), style = Type.Small, color = Palette.Muted)
            Text(dayOfMonth(workout.date), style = Type.Figure, color = Palette.Ink)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(workout.name ?: date, style = Type.Name, color = Palette.Ink, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(
                text = workout.exerciseNames ?: setCount,
                style = Type.Caption,
                color = Palette.Muted,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.semantics { contentDescription = summary },
            )
            if (row.sync != SyncStatus.Synced) SyncStatusLine(row.sync)
        }
        if (workout.exerciseNames != null) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text(workout.setCount.toString(), style = Type.Name, color = Palette.Mint)
                Text(if (workout.setCount == 1) "set" else "sets", style = Type.Small, color = Palette.Muted)
            }
        }
        GlyphIcon(Glyph.Right, tint = Palette.Faint, size = 17.dp)
    }
    HorizontalDivider(color = Palette.Panel)
}
