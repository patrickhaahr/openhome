package com.patrickhaahr.openhome.ui.workout

import android.database.SQLException
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.withResumed
import com.patrickhaahr.openhome.fitness.CorrectionDraft
import com.patrickhaahr.openhome.fitness.CorrectionEntry
import com.patrickhaahr.openhome.fitness.CorrectionSave
import com.patrickhaahr.openhome.fitness.PickedExercise
import com.patrickhaahr.openhome.fitness.SetDraft
import com.patrickhaahr.openhome.fitness.SetField
import com.patrickhaahr.openhome.fitness.WorkoutCorrections
import com.patrickhaahr.openhome.ui.DateField
import com.patrickhaahr.openhome.ui.DayPicker
import com.patrickhaahr.openhome.ui.FormField
import com.patrickhaahr.openhome.ui.Panel
import com.patrickhaahr.openhome.ui.ProblemText
import com.patrickhaahr.openhome.ui.ScreenHeader
import com.patrickhaahr.openhome.ui.ScreenMargin
import com.patrickhaahr.openhome.ui.UnavailableScreen
import com.patrickhaahr.openhome.ui.appViewModel
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphKey
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

@Serializable
private data class CorrectionForm(
    val original: CorrectionDraft,
    val draft: CorrectionDraft,
    val showMissing: Boolean = false,
) {
    val isChanged: Boolean
        get() = draft != original
}

private val FORM_SAVER =
    Saver<CorrectionForm?, String>(
        save = { form -> form?.let { Json.encodeToString(it) } },
        restore = { Json.decodeFromString(it) },
    )

private class WorkoutCorrectionViewModel(
    private val corrections: WorkoutCorrections,
    private val saveScope: CoroutineScope,
    private val workoutId: Long,
) : ViewModel() {
    private val savedNow = MutableStateFlow(false)
    private val problemNow = MutableStateFlow<String?>(null)
    private var saving = false

    val saved: StateFlow<Boolean> = savedNow
    val problem: StateFlow<String?> = problemNow

    suspend fun load(): CorrectionDraft? = corrections.load(workoutId)

    suspend fun pick(exerciseId: Long): PickedExercise? = corrections.pick(exerciseId)

    fun save(draft: CorrectionDraft, onInvalidSets: () -> Unit) {
        if (saving) return
        saving = true
        problemNow.value = null
        saveScope.launch {
            try {
                when (corrections.save(workoutId, draft)) {
                    CorrectionSave.Saved -> savedNow.value = true
                    CorrectionSave.InvalidSets -> {
                        problemNow.value = "Fix the marked Sets to save."
                        onInvalidSets()
                    }
                    CorrectionSave.NoSetsLeft -> problemNow.value = "A Workout needs at least one Set."
                    CorrectionSave.WorkoutGone -> problemNow.value = "This Workout isn't saved on this device."
                }
            } catch (_: SQLException) {
                problemNow.value = "Couldn't save on this device. Please try again."
            } finally {
                saving = false
            }
        }
    }
}

@Composable
fun WorkoutCorrectionRoute(
    workoutId: Long,
    pickedExercise: Long?,
    onPickedExerciseUsed: () -> Unit,
    onAddExercise: () -> Unit,
    onDone: () -> Unit,
) {
    val viewModel = appViewModel { WorkoutCorrectionViewModel(it.corrections, it.saveScope, workoutId) }
    val saved by viewModel.saved.collectAsStateWithLifecycle()
    val problem by viewModel.problem.collectAsStateWithLifecycle()
    var form by rememberSaveable(stateSaver = FORM_SAVER) { mutableStateOf<CorrectionForm?>(null) }
    var workoutGone by rememberSaveable { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        if (form == null) {
            form = viewModel.load()?.let { CorrectionForm(original = it, draft = it) }
            workoutGone = form == null
        }
    }
    LaunchedEffect(pickedExercise, form == null) {
        val current = form
        if (pickedExercise != null && current != null) {
            viewModel.pick(pickedExercise)?.let { picked ->
                form = form?.let { it.copy(draft = it.draft.addingEntry(picked)) }
            }
            onPickedExerciseUsed()
        }
    }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(saved) {
        if (saved) lifecycle.withResumed { onDone() }
    }

    if (workoutGone) {
        UnavailableScreen(title = "Workout not found", message = "This Workout isn't saved on this device.", glyph = Glyph.Rewind)
    }
    form?.let { current ->
        CorrectionContent(
            form = current,
            problem = problem,
            onChange = { change -> form = form?.let { it.copy(draft = change(it.draft)) } },
            onAddExercise = onAddExercise,
            onSave = {
                if (current.isChanged) {
                    viewModel.save(current.draft, onInvalidSets = { form = form?.copy(showMissing = true) })
                } else {
                    onDone()
                }
            },
            onDiscard = onDone,
        )
    }
}

@Composable
private fun CorrectionContent(
    form: CorrectionForm,
    problem: String?,
    onChange: ((CorrectionDraft) -> CorrectionDraft) -> Unit,
    onAddExercise: () -> Unit,
    onSave: () -> Unit,
    onDiscard: () -> Unit,
) {
    val draft = form.draft
    var choosingDate by rememberSaveable { mutableStateOf(false) }
    var confirmingDiscard by rememberSaveable { mutableStateOf(false) }
    val focusManager = LocalFocusManager.current

    BackHandler(enabled = form.isChanged) { confirmingDiscard = true }

    Column(Modifier.fillMaxSize().imePadding()) {
        Column(
            modifier = Modifier.weight(1f).verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            ScreenHeader(title = "Edit Workout", subtitle = "Saves on this device first, then syncs")
            Column(
                modifier = Modifier.padding(horizontal = ScreenMargin),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                DateField(draft.date, { choosingDate = true }, Modifier.fillMaxWidth())
                FormField(
                    value = draft.name,
                    onValueChange = { text -> onChange { it.copy(name = text) } },
                    label = "Name (optional)",
                    glyph = Glyph.Pencil,
                )
                FormField(
                    value = draft.notes,
                    onValueChange = { text -> onChange { it.copy(notes = text) } },
                    label = "Notes (optional)",
                    glyph = Glyph.Note,
                    singleLine = false,
                )
            }
            draft.entries.forEachIndexed { index, entry ->
                key(entry.key) {
                    EntryCard(
                        entry = entry,
                        isFirst = index == 0,
                        isLast = index == draft.entries.lastIndex,
                        showMissing = form.showMissing,
                        onChange = onChange,
                    )
                }
            }
            ActionButton(
                Glyph.Plus, "Add Exercise", onAddExercise,
                modifier = Modifier.fillMaxWidth().padding(horizontal = ScreenMargin),
                tone = KeyTone.Raised,
            )
            Spacer(Modifier.height(4.dp))
        }
        problem?.let { ProblemText(it, Modifier.padding(start = 20.dp, end = 20.dp, top = 8.dp)) }
        ActionButton(
            Glyph.Check,
            "Save Changes",
            {
                focusManager.clearFocus()
                onSave()
            },
            modifier = Modifier.fillMaxWidth().padding(horizontal = ScreenMargin, vertical = 8.dp),
        )
    }

    if (choosingDate) {
        DayPicker(
            date = draft.date,
            onChosen = { date -> onChange { it.copy(date = date.toString()) } },
            onDismiss = { choosingDate = false },
        )
    }
    if (confirmingDiscard) {
        ConfirmDiscard(
            title = "Discard your changes?",
            message = "This Workout stays as it was saved.",
            confirm = "Discard changes",
            keep = "Keep editing",
            onDismiss = { confirmingDiscard = false },
            onConfirm = onDiscard,
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun EntryCard(
    entry: CorrectionEntry,
    isFirst: Boolean,
    isLast: Boolean,
    showMissing: Boolean,
    onChange: ((CorrectionDraft) -> CorrectionDraft) -> Unit,
) {
    val name = entry.exerciseName
    val selectedMeasure = entry.sets.map { it.values.measure }.distinct().singleOrNull()
    Panel(Modifier.fillMaxWidth().padding(horizontal = ScreenMargin), padding = 12.dp, arrangement = Arrangement.spacedBy(8.dp)) {
        Text(text = name, style = Type.Figure, color = Palette.Ink, modifier = Modifier.padding(start = 4.dp, top = 2.dp))
        entry.notes?.let { Text(text = it, style = Type.Body, color = Palette.Muted, modifier = Modifier.padding(start = 4.dp)) }
        FlowRow(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            MeasureSwitch(selectedMeasure, name) { measure -> onChange { it.settingMeasure(entry.key, measure) } }
            Row {
                if (!isFirst) GlyphKey(Glyph.ArrowUp, "Move $name up", { onChange { it.movingEntry(entry.key, -1) } }, tone = KeyTone.Quiet, size = 48.dp)
                if (!isLast) GlyphKey(Glyph.ArrowDown, "Move $name down", { onChange { it.movingEntry(entry.key, 1) } }, tone = KeyTone.Quiet, size = 48.dp)
                GlyphKey(Glyph.Trash, "Remove $name", { onChange { it.removingEntry(entry.key) } }, tone = KeyTone.Quiet, size = 48.dp)
            }
        }
        entry.sets.forEachIndexed { index, set ->
            key(set.key) {
                SetEditor(
                    exercise = name,
                    number = index + 1L,
                    draft = set.values,
                    showMissing = showMissing,
                    onEdit = { field, text ->
                        onChange { draft ->
                            draft.updatingSet(entry.key, set.key) { it.editing(field, text) }
                        }
                    },
                ) {
                    if (entry.sets.size > 1) {
                        GlyphKey(
                            Glyph.Close, "Remove $name set ${index + 1}",
                            { onChange { it.removingSet(entry.key, set.key) } }, tone = KeyTone.Quiet, size = 48.dp,
                        )
                    }
                }
                set.notes?.let { Text(it, style = Type.Caption, color = Palette.Muted, modifier = Modifier.padding(start = 32.dp)) }
            }
        }
        ActionButton(
            Glyph.Plus, "Add set to $name", { onChange { it.addingSet(entry.key) } },
            Modifier.fillMaxWidth(), tone = KeyTone.Raised, label = "Add set", compact = true,
        )
    }
}

private fun SetDraft.editing(field: SetField, text: String): SetDraft =
    when (field) {
        SetField.REPS -> copy(reps = text)
        SetField.DURATION -> copy(durationSeconds = text)
        SetField.ADDED_WEIGHT -> copy(addedWeightKg = text)
        SetField.RPE -> copy(rpe = text)
    }
