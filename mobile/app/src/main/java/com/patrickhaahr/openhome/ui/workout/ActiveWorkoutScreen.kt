package com.patrickhaahr.openhome.ui.workout

import android.database.SQLException
import android.os.SystemClock
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import com.patrickhaahr.openhome.fitness.ActiveEntry
import com.patrickhaahr.openhome.fitness.ActiveWorkout
import com.patrickhaahr.openhome.fitness.ActiveWorkoutRepository
import com.patrickhaahr.openhome.fitness.FinishOutcome
import com.patrickhaahr.openhome.fitness.FitnessRepository
import com.patrickhaahr.openhome.fitness.PreviousPerformance
import com.patrickhaahr.openhome.fitness.RestTimers
import com.patrickhaahr.openhome.fitness.SetField
import com.patrickhaahr.openhome.storage.SetMeasure
import com.patrickhaahr.openhome.ui.DayPicker
import com.patrickhaahr.openhome.ui.EmptyState
import com.patrickhaahr.openhome.ui.ScreenMargin
import com.patrickhaahr.openhome.ui.UnavailableScreen
import com.patrickhaahr.openhome.ui.appViewModel
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphIcon
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type
import java.time.LocalDate
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

sealed interface ActiveLookup {
    data object Loading : ActiveLookup

    data class Loaded(val workout: ActiveWorkout?) : ActiveLookup
}

internal enum class SaveState {
    SAVING,
    SAVED,
    FAILED,
}

internal class ActiveWorkoutViewModel(
    private val repository: ActiveWorkoutRepository,
    fitness: FitnessRepository,
    private val restTimers: RestTimers,
    private val saveScope: CoroutineScope,
) : ViewModel() {
    private val writesInProgress = MutableStateFlow(0)
    private val lastWriteFailed = MutableStateFlow(false)
    private val refusedConfirmations = MutableStateFlow(emptySet<Long>())

    val workout: StateFlow<ActiveLookup> =
        repository.observe()
            .map<ActiveWorkout?, ActiveLookup> { ActiveLookup.Loaded(it) }
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), ActiveLookup.Loading)

    @OptIn(ExperimentalCoroutinesApi::class)
    val previousPerformance: StateFlow<PreviousPerformance?> =
        workout
            .map { (it as? ActiveLookup.Loaded)?.workout?.currentEntry?.exerciseId }
            .distinctUntilChanged()
            .flatMapLatest { exerciseId ->
                if (exerciseId == null) flowOf(null) else fitness.observePreviousPerformance(exerciseId)
            }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

    val saveState: StateFlow<SaveState> =
        combine(writesInProgress, lastWriteFailed) { writing, failed ->
            when {
                writing > 0 -> SaveState.SAVING
                failed -> SaveState.FAILED
                else -> SaveState.SAVED
            }
        }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), SaveState.SAVED)

    val refusedSets: StateFlow<Set<Long>> = refusedConfirmations.asStateFlow()

    fun setDate(date: LocalDate) = save { repository.setDate(date.toString()) }

    fun setName(name: String) = save { repository.setName(name) }

    fun setNotes(notes: String) = save { repository.setNotes(notes) }

    fun goToEntry(entryId: Long) = save { repository.goToEntry(entryId) }

    fun addSet(entryId: Long) = save { repository.addSet(entryId) }

    fun repeatLastSet(entryId: Long) = save { repository.repeatLastSet(entryId) }

    fun removeLastSet(entryId: Long) = save { repository.removeLastSet(entryId) }

    fun completeExercise(entryId: Long) = save {
        val completion = repository.completeExercise(entryId)
        refusedConfirmations.update { it + completion.refused }
    }

    fun removeEntry(entryId: Long) = save { repository.removeEntry(entryId) }

    fun setMeasure(entryId: Long, measure: SetMeasure) = save { repository.setMeasure(entryId, measure) }

    fun editSet(setId: Long, field: SetField, text: String) = save {
        repository.editSet(setId, field, text)
        refusedConfirmations.update { it - setId }
    }

    fun setCompleted(setId: Long, completed: Boolean) = save {
        if (!repository.setCompleted(setId, completed)) refusedConfirmations.update { it + setId }
    }

    fun adjustRest(exerciseId: Long, deltaSeconds: Long) = save { restTimers.adjust(exerciseId, deltaSeconds) }

    fun setRestEnabled(exerciseId: Long, enabled: Boolean) = save { restTimers.setEnabled(exerciseId, enabled) }

    fun finish(omitUnchecked: Boolean, onFinished: () -> Unit) = save {
        if (repository.finish(omitUnchecked) is FinishOutcome.Finished) onFinished()
    }

    fun discard(onDiscarded: () -> Unit) = save {
        repository.discard()
        onDiscarded()
    }

    private fun save(change: suspend () -> Unit) {
        writesInProgress.update { it + 1 }
        saveScope.launch {
            try {
                change()
                lastWriteFailed.value = false
            } catch (_: SQLException) {
                lastWriteFailed.value = true
            } finally {
                writesInProgress.update { it - 1 }
            }
        }
    }
}

@Composable
fun ActiveWorkoutRoute(onAddExercise: () -> Unit, onFinished: () -> Unit, onDiscarded: () -> Unit) {
    val viewModel = appViewModel { ActiveWorkoutViewModel(it.activeWorkout, it.fitness, it.restTimers, it.saveScope) }
    val lookup by viewModel.workout.collectAsStateWithLifecycle()
    val saveState by viewModel.saveState.collectAsStateWithLifecycle()
    val refusedSets by viewModel.refusedSets.collectAsStateWithLifecycle()
    val previousPerformance by viewModel.previousPerformance.collectAsStateWithLifecycle()

    when (val current = lookup) {
        ActiveLookup.Loading -> Unit
        is ActiveLookup.Loaded ->
            when (val workout = current.workout) {
                null -> UnavailableScreen(title = "No Active Workout", message = "Start one from the Workout tab.", glyph = Glyph.Barbell)
                else ->
                    ActiveWorkoutContent(
                        workout = workout,
                        saveState = saveState,
                        refusedSets = refusedSets,
                        previousPerformance = previousPerformance,
                        viewModel = viewModel,
                        onAddExercise = onAddExercise,
                        onFinished = onFinished,
                        onDiscarded = onDiscarded,
                    )
            }
    }
}

@Composable
private fun ActiveWorkoutContent(
    workout: ActiveWorkout,
    saveState: SaveState,
    refusedSets: Set<Long>,
    previousPerformance: PreviousPerformance?,
    viewModel: ActiveWorkoutViewModel,
    onAddExercise: () -> Unit,
    onFinished: () -> Unit,
    onDiscarded: () -> Unit,
) {
    var choosingDate by rememberSaveable { mutableStateOf(false) }
    var reviewingFinish by rememberSaveable { mutableStateOf(false) }
    var confirmingDiscard by rememberSaveable { mutableStateOf(false) }
    val current = workout.currentEntry
    val listState = rememberLazyListState()

    var shownEntryId by rememberSaveable { mutableStateOf(current?.id) }
    LaunchedEffect(current?.id) {
        if (current?.id != shownEntryId) {
            shownEntryId = current?.id
            listState.scrollToItem(0)
        }
    }

    val shownAt = remember(current?.id) { SystemClock.uptimeMillis() }
    val complete: @Composable () -> Unit = {
        current?.let { CompleteExerciseButton(it, viewModel, shownAt, Modifier.padding(horizontal = ScreenMargin, vertical = 8.dp)) }
    }
    BoxWithConstraints(Modifier.fillMaxSize().imePadding()) {
        val inlineCompletion = maxHeight < 320.dp
        val emptyHeight = maxHeight * 0.65f
        Column(Modifier.fillMaxSize()) {
            SessionBar(
                workout = workout,
                saveState = saveState,
                onDiscard = { confirmingDiscard = true },
                onFinish = {
                    if (workout.hasOnlyConfirmedSets()) {
                        viewModel.finish(omitUnchecked = false, onFinished)
                    } else {
                        reviewingFinish = true
                    }
                },
            )
            LazyColumn(
                state = listState,
                modifier = Modifier.weight(1f),
                contentPadding = PaddingValues(top = 4.dp, bottom = 16.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                item(key = "details") { SessionDetails(workout, viewModel) { choosingDate = true } }
                if (current == null) {
                    item {
                        Box(Modifier.fillMaxWidth().heightIn(min = emptyHeight), contentAlignment = Alignment.Center) {
                            EmptyState(
                                title = "Choose your first exercise",
                                message = "Pick from your Library or create an exercise. Your sets are saved as you go.",
                                glyph = Glyph.Barbell,
                            ) {
                                ActionButton(Glyph.Plus, "Add Exercise", onAddExercise)
                            }
                        }
                    }
                } else {
                    item {
                        ExerciseRail(
                            workout.entries,
                            current,
                            onGoTo = viewModel::goToEntry,
                            onAddExercise = onAddExercise,
                            modifier = Modifier.padding(horizontal = ScreenMargin),
                        )
                    }
                    item(key = current.id) {
                        ExerciseFocus(current, previousPerformance, refusedSets, viewModel)
                    }
                    if (inlineCompletion) item(key = "complete") { complete() }
                }
            }
            if (!inlineCompletion && current != null) {
                HorizontalDivider(color = Palette.Line)
                complete()
            }
        }
    }

    if (choosingDate) {
        DayPicker(
            date = workout.date,
            onChosen = viewModel::setDate,
            onDismiss = { choosingDate = false },
        )
    }
    if (reviewingFinish) {
        FinishReview(
            workout,
            onReturn = { reviewingFinish = false },
            onOmitAndFinish = {
                reviewingFinish = false
                viewModel.finish(omitUnchecked = true, onFinished)
            },
        )
    }
    if (confirmingDiscard) {
        ConfirmDiscard(
            title = "Discard this Workout?",
            message = "Its Exercises and Sets will be deleted from this device.",
            confirm = "Discard",
            onDismiss = { confirmingDiscard = false },
            onConfirm = { viewModel.discard(onDiscarded) },
        )
    }
}

internal fun ActiveWorkout.hasOnlyConfirmedSets(): Boolean =
    entries.isNotEmpty() && entries.all { entry -> entry.sets.all { it.completed } }

@Composable
internal fun ConfirmDiscard(
    title: String,
    message: String,
    confirm: String,
    keep: String = "Keep logging",
    onDismiss: () -> Unit,
    onConfirm: () -> Unit,
) {
    KeyDialog(
        onDismiss = onDismiss,
        title = title,
        message = message,
        glyph = Glyph.Trash,
        confirm = {
            ActionButton(
                Glyph.Trash,
                confirm,
                {
                    onDismiss()
                    onConfirm()
                },
                tone = KeyTone.Alarm,
                compact = true,
            )
        },
        dismiss = { ActionButton(null, keep, onDismiss, tone = KeyTone.Quiet, compact = true) },
    )
}

@Composable
internal fun KeyDialog(
    onDismiss: () -> Unit,
    title: String,
    message: String,
    glyph: Glyph,
    confirm: @Composable () -> Unit,
    dismiss: @Composable () -> Unit,
    content: @Composable () -> Unit = {},
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Palette.Panel,
        icon = { GlyphIcon(glyph, tint = if (glyph == Glyph.Trash) Palette.Alarm else Palette.Sun, size = 32.dp) },
        title = { Text(title, style = Type.Figure, color = Palette.Ink) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(message, style = Type.Body, color = Palette.Muted)
                content()
            }
        },
        confirmButton = { confirm() },
        dismissButton = { dismiss() },
    )
}

private const val COMPLETE_GUARD_MILLIS = 400L

@Composable
private fun CompleteExerciseButton(entry: ActiveEntry, viewModel: ActiveWorkoutViewModel, shownAt: Long, modifier: Modifier) {
    val focusManager = LocalFocusManager.current
    val onClick = {
        if (SystemClock.uptimeMillis() - shownAt >= COMPLETE_GUARD_MILLIS) {
            focusManager.clearFocus()
            viewModel.completeExercise(entry.id)
        }
    }
    ActionButton(
        Glyph.CheckDouble,
        "Complete ${entry.exerciseName}",
        onClick,
        modifier = modifier.fillMaxWidth(),
        tone = if (entry.sets.all { it.completed }) KeyTone.Confirmed else KeyTone.Sun,
        label = "Complete Exercise",
    )
}
