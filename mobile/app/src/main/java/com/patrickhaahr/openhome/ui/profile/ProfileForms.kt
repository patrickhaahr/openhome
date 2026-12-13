package com.patrickhaahr.openhome.ui.profile

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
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
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import com.patrickhaahr.openhome.fitness.BodyWeightSave
import com.patrickhaahr.openhome.fitness.EARLIEST_BIRTH_DATE
import com.patrickhaahr.openhome.fitness.PROFILE_SEXES
import com.patrickhaahr.openhome.fitness.Profile
import com.patrickhaahr.openhome.fitness.ProfileDraft
import com.patrickhaahr.openhome.fitness.ProfileRecords
import com.patrickhaahr.openhome.fitness.ProfileSave
import com.patrickhaahr.openhome.fitness.latestBirthDate
import com.patrickhaahr.openhome.ui.DateField
import com.patrickhaahr.openhome.ui.DayPicker
import com.patrickhaahr.openhome.ui.FormField
import com.patrickhaahr.openhome.ui.ProblemText
import com.patrickhaahr.openhome.ui.ScreenHeader
import com.patrickhaahr.openhome.ui.ScreenMargin
import com.patrickhaahr.openhome.ui.appViewModel
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.Choice
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphKey
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.formatDay
import com.patrickhaahr.openhome.ui.formatKilograms
import com.patrickhaahr.openhome.ui.plainNumber
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type
import java.time.LocalDate
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

private const val SAVED_FIRST = "Saved on this device first, then synced over Wi-Fi."
private const val SAVE_FAILED = "Couldn't save on this device. Please try again."

private data class ProfileProblems(
    val height: String? = null,
    val maxHeartRate: String? = null,
    val birthDate: String? = null,
    val general: String? = null,
)

private data class BodyWeightProblems(val weight: String? = null, val date: String? = null, val general: String? = null)

private class ProfileFormsViewModel(
    private val records: ProfileRecords,
    private val saveScope: CoroutineScope,
) : ViewModel() {
    private val loadedNow = MutableStateFlow<Profile?>(null)
    private val profileProblemsNow = MutableStateFlow(ProfileProblems())
    private val bodyWeightProblemsNow = MutableStateFlow(BodyWeightProblems())
    private var saving = false

    val loaded: StateFlow<Profile?> = loadedNow
    val profileProblems: StateFlow<ProfileProblems> = profileProblemsNow
    val bodyWeightProblems: StateFlow<BodyWeightProblems> = bodyWeightProblemsNow

    fun loadProfile() {
        viewModelScope.launch { loadedNow.value = records.loadProfile() ?: Profile(null, null, null, null) }
    }

    fun saveProfile(draft: ProfileDraft, onSaved: () -> Unit) {
        if (saving) return
        saving = true
        saveScope.launch {
            when (val outcome = runCatching { records.saveProfile(draft) }.getOrNull()) {
                ProfileSave.Saved -> return@launch onSaved()
                is ProfileSave.Invalid ->
                    profileProblemsNow.value =
                        outcome.problems.let { ProfileProblems(it.height, it.maxHeartRate, it.birthDate) }
                null -> profileProblemsNow.value = ProfileProblems(general = SAVE_FAILED)
            }
            saving = false
        }
    }

    fun bodyWeightDateChanged() {
        bodyWeightProblemsNow.value = bodyWeightProblemsNow.value.copy(date = null)
    }

    fun recordBodyWeight(date: LocalDate, weightKg: String, onSaved: () -> Unit) {
        if (saving) return
        saving = true
        saveScope.launch {
            when (val outcome = runCatching { records.recordBodyWeight(date, weightKg) }.getOrNull()) {
                BodyWeightSave.Saved -> return@launch onSaved()
                BodyWeightSave.InvalidWeight ->
                    bodyWeightProblemsNow.value = BodyWeightProblems(weight = "Enter a weight in kg above 0")
                is BodyWeightSave.AlreadyRecorded ->
                    bodyWeightProblemsNow.value =
                        BodyWeightProblems(
                            date =
                                "${formatDay(outcome.existing.date)} is already recorded as " +
                                    "${formatKilograms(outcome.existing.weightKg)}. Each date is recorded once, so " +
                                    "that record stays as it is. Choose another date.",
                        )
                null -> bodyWeightProblemsNow.value = BodyWeightProblems(general = SAVE_FAILED)
            }
            saving = false
        }
    }
}

@Composable
private fun profileFormsViewModel(): ProfileFormsViewModel =
    appViewModel { ProfileFormsViewModel(it.profileRecords, it.saveScope) }

@Composable
fun EditProfileRoute(onSaved: () -> Unit) {
    val viewModel = profileFormsViewModel()
    val loaded by viewModel.loaded.collectAsStateWithLifecycle()
    val problems by viewModel.profileProblems.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) { viewModel.loadProfile() }
    loaded?.let { profile ->
        ProfileForm(initial = profile, problems = problems, onSave = { viewModel.saveProfile(it, onSaved) })
    }
}

@Composable
private fun ProfileForm(initial: Profile, problems: ProfileProblems, onSave: (ProfileDraft) -> Unit) {
    var height by rememberSaveable { mutableStateOf(initial.heightCm?.let(::plainNumber).orEmpty()) }
    var sex by rememberSaveable { mutableStateOf(initial.sex) }
    var birthDate by rememberSaveable { mutableStateOf(initial.birthDate) }
    var maxHeartRate by rememberSaveable { mutableStateOf(initial.maxHeartRateBpm?.toString().orEmpty()) }
    var choosingBirthDate by rememberSaveable { mutableStateOf(false) }

    Column(Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState())) {
        ScreenHeader(title = "Edit Profile")
        Column(
            modifier = Modifier.fillMaxWidth().padding(horizontal = ScreenMargin).padding(bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            FormField(
                value = height,
                onValueChange = { height = it },
                label = "Height in cm (optional)",
                caption = "Height (optional)",
                glyph = Glyph.Ruler,
                unit = "cm",
                problem = problems.height,
                keyboardType = KeyboardType.Decimal,
            )
            SexField(selected = sex, stored = initial.sex, onSelect = { sex = it })
            BirthDateField(
                date = birthDate,
                problem = problems.birthDate,
                onChoose = { choosingBirthDate = true },
                onClear = { birthDate = null },
            )
            FormField(
                value = maxHeartRate,
                onValueChange = { maxHeartRate = it },
                label = "Max Heart Rate in bpm (optional)",
                caption = "Max Heart Rate (optional)",
                glyph = Glyph.Heart,
                unit = "bpm",
                problem = problems.maxHeartRate,
                keyboardType = KeyboardType.Number,
            )
            problems.general?.let { ProblemText(it) }
            ActionButton(
                Glyph.Check,
                "Save Profile",
                { onSave(ProfileDraft(height, sex, birthDate, maxHeartRate)) },
                modifier = Modifier.fillMaxWidth(),
            )
            Text(SAVED_FIRST, style = Type.Caption, color = Palette.Muted)
        }
    }
    if (choosingBirthDate) {
        DayPicker(
            date = birthDate,
            earliest = EARLIEST_BIRTH_DATE,
            latest = latestBirthDate(),
            onChosen = { birthDate = it.toString() },
            onDismiss = { choosingBirthDate = false },
        )
    }
}

@Composable
private fun SexField(selected: String?, stored: String?, onSelect: (String?) -> Unit) {
    val choices = (PROFILE_SEXES + listOfNotNull(stored)).distinct()
    Text("Sex (optional)", style = Type.Label, color = Palette.Muted)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        choices.forEach { sex ->
            Choice(
                label = sex.replaceFirstChar(Char::uppercase),
                checked = selected == sex,
                onClick = { onSelect(sex.takeUnless { it == selected }) },
                modifier = Modifier.weight(1f),
                glyph = when (sex) {
                    "male" -> Glyph.Male
                    "female" -> Glyph.Female
                    else -> null
                },
            )
        }
    }
}

@Composable
private fun BirthDateField(date: String?, problem: String?, onChoose: () -> Unit, onClear: () -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        DateField(date, onChoose, Modifier.weight(1f), label = "Birth date (optional)")
        if (date != null) GlyphKey(Glyph.Close, "Clear birth date", onClear, tone = KeyTone.Quiet, size = 48.dp)
    }
    problem?.let { ProblemText(it) }
}

@Composable
fun RecordBodyWeightRoute(onSaved: () -> Unit) {
    val viewModel = profileFormsViewModel()
    val problems by viewModel.bodyWeightProblems.collectAsStateWithLifecycle()
    var date by rememberSaveable { mutableStateOf(LocalDate.now().toString()) }
    var weight by rememberSaveable { mutableStateOf("") }
    var choosingDate by rememberSaveable { mutableStateOf(false) }

    Column(Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState())) {
        ScreenHeader(title = "Record Body Weight")
        Column(
            modifier = Modifier.fillMaxWidth().padding(horizontal = ScreenMargin).padding(bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            DateField(date, { choosingDate = true }, Modifier.fillMaxWidth())
            problems.date?.let { ProblemText(it) }
            FormField(
                value = weight,
                onValueChange = { weight = it },
                label = "Weight in kg",
                glyph = Glyph.Scale,
                unit = "kg",
                problem = problems.weight,
                keyboardType = KeyboardType.Decimal,
            )
            problems.general?.let { ProblemText(it) }
            ActionButton(
                Glyph.Check,
                "Save Body Weight",
                { viewModel.recordBodyWeight(LocalDate.parse(date), weight, onSaved) },
                modifier = Modifier.fillMaxWidth(),
            )
            Text(SAVED_FIRST, style = Type.Caption, color = Palette.Muted)
        }
    }
    if (choosingDate) {
        DayPicker(
            date = date,
            onChosen = {
                date = it.toString()
                viewModel.bodyWeightDateChanged()
            },
            onDismiss = { choosingDate = false },
        )
    }
}
