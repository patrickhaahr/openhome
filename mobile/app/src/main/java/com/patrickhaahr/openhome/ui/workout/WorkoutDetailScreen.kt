package com.patrickhaahr.openhome.ui.workout

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import com.patrickhaahr.openhome.fitness.ActiveWorkout
import com.patrickhaahr.openhome.fitness.ActiveWorkoutRepository
import com.patrickhaahr.openhome.fitness.FitnessRepository
import com.patrickhaahr.openhome.fitness.Workout
import com.patrickhaahr.openhome.fitness.WorkoutEntry
import com.patrickhaahr.openhome.fitness.WorkoutSet
import com.patrickhaahr.openhome.sync.FitnessSyncStatus
import com.patrickhaahr.openhome.sync.SyncSnapshot
import com.patrickhaahr.openhome.sync.SyncStatus
import com.patrickhaahr.openhome.ui.EmptyState
import com.patrickhaahr.openhome.ui.Panel
import com.patrickhaahr.openhome.ui.ScreenHeader
import com.patrickhaahr.openhome.ui.ScreenMargin
import com.patrickhaahr.openhome.ui.SectionTitle
import com.patrickhaahr.openhome.ui.UnavailableScreen
import com.patrickhaahr.openhome.ui.appViewModel
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.formatDay
import com.patrickhaahr.openhome.ui.formatKilograms
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type
import java.time.LocalDate
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

private val SET_NUMBER_WIDTH = 30.dp

private sealed interface WorkoutLookup {
    data object Loading : WorkoutLookup

    data class Loaded(val workout: Workout?) : WorkoutLookup
}

private class WorkoutDetailViewModel(
    fitness: FitnessRepository,
    private val activeWorkouts: ActiveWorkoutRepository,
    private val syncStatus: FitnessSyncStatus,
    private val saveScope: CoroutineScope,
    private val workoutId: Long,
) : ViewModel() {
    val lookup: StateFlow<WorkoutLookup> =
        fitness.observeWorkout(workoutId)
            .map<Workout?, WorkoutLookup> { WorkoutLookup.Loaded(it) }
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), WorkoutLookup.Loading)

    val sync: StateFlow<SyncStatus?> =
        syncStatus.observe()
            .map<SyncSnapshot, SyncStatus?> { it.workout(workoutId) }
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

    val activeWorkout: StateFlow<ActiveLookup> =
        activeWorkouts.observe()
            .map<ActiveWorkout?, ActiveLookup> { ActiveLookup.Loaded(it) }
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), ActiveLookup.Loading)

    fun syncNow() {
        saveScope.launch { syncStatus.syncNow() }
    }

    fun repeat(onStarted: () -> Unit) {
        saveScope.launch {
            if (activeWorkouts.repeat(workoutId, LocalDate.now().toString())) onStarted()
        }
    }
}

@Composable
fun WorkoutDetailRoute(workoutId: Long, onEdit: () -> Unit, onOpenActiveWorkout: () -> Unit) {
    val viewModel =
        appViewModel { WorkoutDetailViewModel(it.fitness, it.activeWorkout, it.syncStatus, it.saveScope, workoutId) }
    val lookup by viewModel.lookup.collectAsStateWithLifecycle()
    val sync by viewModel.sync.collectAsStateWithLifecycle()
    val active by viewModel.activeWorkout.collectAsStateWithLifecycle()
    when (val current = lookup) {
        WorkoutLookup.Loading -> Unit
        is WorkoutLookup.Loaded ->
            when (val workout = current.workout) {
                null -> UnavailableScreen(title = "Workout not found", message = "This Workout isn't saved on this device.", glyph = Glyph.Rewind)
                else ->
                    WorkoutDetail(
                        workout, sync, active,
                        onSyncNow = viewModel::syncNow,
                        onRepeat = { viewModel.repeat(onOpenActiveWorkout) },
                        onResume = onOpenActiveWorkout,
                        onEdit = onEdit,
                    )
            }
    }
}

@Composable
private fun WorkoutDetail(
    workout: Workout,
    sync: SyncStatus?,
    active: ActiveLookup,
    onSyncNow: () -> Unit,
    onRepeat: () -> Unit,
    onResume: () -> Unit,
    onEdit: () -> Unit,
) {
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = 24.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            ScreenHeader(
                title = workout.name ?: formatDay(workout.date),
                subtitle = if (workout.name == null) null else formatDay(workout.date),
            ) {
                ActionButton(Glyph.Pencil, "Edit Workout", onEdit, tone = KeyTone.Raised, label = "Edit", compact = true)
            }
            Column(Modifier.padding(horizontal = ScreenMargin), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                sync?.let { SyncStatusLine(it, onSyncNow = onSyncNow) }
                workout.notes?.let { Text(it, style = Type.Body, color = Palette.Muted) }
                if (active is ActiveLookup.Loaded) {
                    if (active.workout == null) {
                        ActionButton(Glyph.Repeat, "Repeat This Workout", onRepeat, Modifier.fillMaxWidth())
                    } else {
                        ActionButton(Glyph.Play, "Resume Workout", onResume, Modifier.fillMaxWidth(), tone = KeyTone.Raised)
                        Text("Finish or discard your Active Workout to repeat this one.", style = Type.Caption, color = Palette.Muted)
                    }
                }
            }
        }
        if (workout.entries.isEmpty()) {
            item { EmptyState(title = "No Exercises", message = "This Workout has no logged Exercises.") }
        }
        items(workout.entries, key = { it.id }) { WorkoutEntryCard(it) }
    }
}

@Composable
private fun WorkoutEntryCard(entry: WorkoutEntry) {
    Panel(Modifier.fillMaxWidth().padding(horizontal = ScreenMargin), arrangement = Arrangement.spacedBy(8.dp)) {
        SectionTitle(entry.exerciseName, categoryGlyph(entry.exerciseCategory), Palette.Lilac)
        entry.notes?.let { Text(text = it, style = Type.Body, color = Palette.Muted) }
        entry.sets.forEach { set ->
            HorizontalDivider(color = Palette.Raised)
            SetRow(set)
        }
    }
}

@Composable
private fun SetRow(set: WorkoutSet) {
    Column {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = set.setNumber.toString(),
                style = Type.Small,
                color = Palette.Muted,
                modifier = Modifier.width(SET_NUMBER_WIDTH),
            )
            Text(describePerformance(set), style = Type.Body, color = Palette.Ink, modifier = Modifier.weight(1f))
            set.rpe?.let { Text("RPE $it", style = Type.Label, color = Palette.Mint) }
        }
        set.notes?.let {
            Text(text = it, style = Type.Body, color = Palette.Muted, modifier = Modifier.padding(start = SET_NUMBER_WIDTH))
        }
    }
}

fun describePerformance(set: WorkoutSet): String {
    val amount =
        listOfNotNull(
            set.reps?.let { if (it == 1L) "1 rep" else "$it reps" },
            set.durationSeconds?.let { "$it s" },
        )
    val load = set.addedWeightKg?.let { "+${formatKilograms(it)}" } ?: "Bodyweight"
    return (amount + load).joinToString(separator = " · ")
}
