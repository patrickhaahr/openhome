package com.patrickhaahr.openhome.ui.workout

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import com.patrickhaahr.openhome.fitness.ActiveWorkout
import com.patrickhaahr.openhome.fitness.ActiveWorkoutRepository
import com.patrickhaahr.openhome.fitness.FitnessOverview
import com.patrickhaahr.openhome.fitness.FitnessRepository
import com.patrickhaahr.openhome.fitness.RefusedExercise
import com.patrickhaahr.openhome.fitness.WorkoutSummary
import com.patrickhaahr.openhome.sync.FitnessSyncStatus
import com.patrickhaahr.openhome.sync.SyncSnapshot
import com.patrickhaahr.openhome.sync.SyncStatus
import com.patrickhaahr.openhome.ui.PanelShape
import com.patrickhaahr.openhome.ui.RootHeader
import com.patrickhaahr.openhome.ui.ScreenMargin
import com.patrickhaahr.openhome.ui.appViewModel
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphIcon
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.design.Valley
import com.patrickhaahr.openhome.ui.design.key
import com.patrickhaahr.openhome.ui.formatDay
import com.patrickhaahr.openhome.ui.pluralize
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type
import java.time.LocalDate
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

class WorkoutViewModel(
    fitness: FitnessRepository,
    private val activeWorkouts: ActiveWorkoutRepository,
    private val syncStatus: FitnessSyncStatus,
    private val saveScope: CoroutineScope,
) : ViewModel() {
    val overview: StateFlow<FitnessOverview?> =
        fitness.observeOverview().stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

    val activeWorkout: StateFlow<ActiveLookup> =
        activeWorkouts.observe()
            .map<ActiveWorkout?, ActiveLookup> { ActiveLookup.Loaded(it) }
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), ActiveLookup.Loading)

    val sync: StateFlow<SyncStatus?> =
        syncStatus.observe()
            .map<SyncSnapshot, SyncStatus?> { it.overall }
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

    val refusedExercises: StateFlow<List<RefusedExercise>> =
        combine(fitness.observeExercises(), syncStatus.observe()) { exercises, snapshot ->
            exercises.mapNotNull { exercise ->
                snapshot.exerciseRefusal(exercise.id)?.let { RefusedExercise(exercise, it) }
            }
        }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyList())

    val profileNeedsTheUser: StateFlow<Boolean> =
        syncStatus.observe()
            .map { it.profileNeedsTheUser }
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), false)

    fun startEmpty(onStarted: () -> Unit) {
        saveScope.launch {
            activeWorkouts.startEmpty(LocalDate.now().toString())
            onStarted()
        }
    }

    fun repeat(workout: WorkoutSummary, onStarted: () -> Unit) {
        saveScope.launch {
            if (activeWorkouts.repeat(workout.id, LocalDate.now().toString())) onStarted()
        }
    }

    fun syncNow() {
        saveScope.launch { syncStatus.syncNow() }
    }
}

@Composable
fun WorkoutRoute(
    onOpenHistory: () -> Unit,
    onOpenLibrary: () -> Unit,
    onFixExercise: (Long) -> Unit,
    onOpenProfile: () -> Unit,
    onOpenActiveWorkout: () -> Unit,
) {
    val viewModel =
        appViewModel { WorkoutViewModel(it.fitness, it.activeWorkout, it.syncStatus, it.saveScope) }
    val overview by viewModel.overview.collectAsStateWithLifecycle()
    val active by viewModel.activeWorkout.collectAsStateWithLifecycle()
    val sync by viewModel.sync.collectAsStateWithLifecycle()
    val refusedExercises by viewModel.refusedExercises.collectAsStateWithLifecycle()
    val profileNeedsTheUser by viewModel.profileNeedsTheUser.collectAsStateWithLifecycle()
    val workout = (active as? ActiveLookup.Loaded)?.workout
    val startEmpty = { viewModel.startEmpty(onOpenActiveWorkout) }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val spaceForControls = 468.dp * LocalDensity.current.fontScale.coerceAtLeast(1f)
        val artwork = (maxHeight - spaceForControls).coerceIn(108.dp, (maxWidth * 0.53f).coerceAtLeast(108.dp))
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
            RootHeader("Training", onOpenProfile) {
                if (sync == SyncStatus.Synced) SyncStatusLine(SyncStatus.Synced)
            }
            Column(
                modifier = Modifier.fillMaxWidth().padding(horizontal = ScreenMargin).padding(bottom = 16.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                sync?.takeUnless { it == SyncStatus.Synced }?.let { SyncStatusLine(it, onSyncNow = viewModel::syncNow) }
                refusedExercises.forEach { row ->
                    RefusedCard(
                        title = row.exercise.name,
                        message = exerciseRefusalMessage(row.problem),
                        description = "Fix Exercise",
                        onClick = { onFixExercise(row.exercise.id) },
                    )
                }
                if (profileNeedsTheUser) {
                    RefusedCard(
                        title = "Profile and Body Weight",
                        message = "OpenHome refused a change. Tap to review it.",
                        description = "Open Profile",
                        onClick = onOpenProfile,
                    )
                }
                overview?.let { loaded ->
                    val latest = loaded.latestWorkout
                    if (active is ActiveLookup.Loaded) {
                        Column(Modifier.fillMaxWidth().clip(PanelShape).background(Palette.Panel)) {
                            Valley(Modifier.height(artwork))
                            Column(
                                Modifier.padding(start = 18.dp, end = 18.dp, top = 6.dp, bottom = 18.dp),
                                verticalArrangement = Arrangement.spacedBy(14.dp),
                            ) {
                                when {
                                    workout != null -> {
                                        ActiveSummary(workout)
                                        ActionButton(Glyph.Play, "Resume Workout", onOpenActiveWorkout, Modifier.fillMaxWidth())
                                    }
                                    latest != null -> {
                                        LastWorkout(latest)
                                        ActionButton(
                                            Glyph.Repeat, "Repeat Last Workout",
                                            { viewModel.repeat(latest, onOpenActiveWorkout) },
                                            Modifier.fillMaxWidth(),
                                        )
                                    }
                                    else -> {
                                        LastWorkout(null)
                                        ActionButton(Glyph.Plus, "Start Empty", startEmpty, Modifier.fillMaxWidth())
                                    }
                                }
                            }
                        }
                        if (workout != null) {
                            LastWorkout(latest, compact = true)
                        } else if (latest != null) {
                            ActionButton(Glyph.Plus, "Start Empty", startEmpty, Modifier.fillMaxWidth(), tone = KeyTone.Raised)
                        }
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        CollectionLink(
                            Glyph.Rewind, Palette.Mint, "History",
                            pluralize(loaded.workoutCount, "Workout"), "on this device",
                            onOpenHistory, Modifier.weight(1f),
                        )
                        CollectionLink(
                            Glyph.Stack, Palette.Lilac, "Library",
                            pluralize(loaded.exerciseCount, "Exercise"), "in your Library",
                            onOpenLibrary, Modifier.weight(1f),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ActiveSummary(workout: ActiveWorkout) {
    val total = workout.entries.sumOf { it.sets.size }
    val confirmed = workout.entries.sumOf { entry -> entry.sets.count { it.completed } }
    val progress = "${formatDay(workout.date)} · ${pluralize(confirmed, "Set")} confirmed"
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text("IN PROGRESS", style = Type.Kicker, color = Palette.Mint)
        Text(
            workout.name.ifBlank { "Active Workout" },
            style = Type.Title,
            color = Palette.Ink,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            "${formatDay(workout.date)}  ·  $confirmed / $total sets",
            style = Type.Caption,
            color = Palette.Muted,
            modifier = Modifier.semantics { contentDescription = progress },
        )
        LinearProgressIndicator(
            progress = { if (total == 0) 0f else confirmed.toFloat() / total },
            color = Palette.Mint,
            trackColor = Palette.Line,
            modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
        )
    }
}

@Composable
private fun LastWorkout(latest: WorkoutSummary?, compact: Boolean = false) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                "LAST WORKOUT",
                style = Type.Kicker,
                color = Palette.Sun,
                modifier = Modifier.weight(1f).semantics {
                    contentDescription = "Last Workout"
                    heading()
                },
            )
            if (latest != null) Text(pluralize(latest.setCount, "set"), style = Type.Label, color = Palette.Muted)
        }
        val date = latest?.let { formatDay(it.date) }
        Text(
            latest?.name ?: date ?: "No Workouts yet",
            style = if (compact) Type.Name else Type.Title,
            color = Palette.Ink,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        if (latest?.name != null && date != null) Text(date, style = Type.Caption, color = Palette.Muted)
        val exercises = if (latest == null) "Workouts you log will appear here." else latest.exerciseNames
        if (!exercises.isNullOrBlank()) {
            Text(exercises, style = Type.Caption, color = Palette.Muted, maxLines = if (compact) 1 else 2, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
private fun CollectionLink(
    glyph: Glyph,
    tint: Color,
    title: String,
    count: String,
    location: String,
    onClick: () -> Unit,
    modifier: Modifier,
) {
    Column(
        modifier
            .key(title, onClick, shape = PanelShape, depth = 0.98f)
            .background(Palette.Panel)
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            GlyphIcon(glyph, tint = tint, size = 25.dp)
            Spacer(Modifier.weight(1f))
            GlyphIcon(Glyph.Right, tint = Palette.Faint, size = 18.dp)
        }
        Text(title, style = Type.Name, color = Palette.Ink, modifier = Modifier.padding(top = 6.dp))
        Text(count, style = Type.Caption, color = Palette.Muted, modifier = Modifier.semantics { contentDescription = "$count $location" })
    }
}

@Composable
private fun RefusedCard(title: String, message: String, description: String, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 72.dp)
            .key(description, onClick, shape = PanelShape, depth = 0.98f)
            .background(Palette.AlarmDeep, PanelShape)
            .padding(horizontal = 20.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        GlyphIcon(Glyph.Warn, tint = Palette.Alarm, size = 26.dp)
        Column(Modifier.weight(1f)) {
            Text(text = title, style = Type.Name, color = Palette.Ink)
            Text(text = message, style = Type.Body, color = Palette.Alarm)
        }
        GlyphIcon(Glyph.Right, tint = Palette.Muted, size = 20.dp)
    }
}
