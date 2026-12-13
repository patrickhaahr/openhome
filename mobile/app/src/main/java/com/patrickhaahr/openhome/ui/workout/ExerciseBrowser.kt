package com.patrickhaahr.openhome.ui.workout

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import com.patrickhaahr.openhome.fitness.EXERCISE_CATEGORIES
import com.patrickhaahr.openhome.fitness.Exercise
import com.patrickhaahr.openhome.fitness.ExerciseFilter
import com.patrickhaahr.openhome.fitness.muscleGroups
import com.patrickhaahr.openhome.storage.SyncProblem
import com.patrickhaahr.openhome.ui.EmptyState
import com.patrickhaahr.openhome.ui.FieldShape
import com.patrickhaahr.openhome.ui.FormField
import com.patrickhaahr.openhome.ui.PanelShape
import com.patrickhaahr.openhome.ui.ScreenHeader
import com.patrickhaahr.openhome.ui.ScreenMargin
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.Choice
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphIcon
import com.patrickhaahr.openhome.ui.design.GlyphKey
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.design.key
import com.patrickhaahr.openhome.ui.pluralize
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type

sealed interface LibraryLookup<out T> {
    data object Loading : LibraryLookup<Nothing>

    data class Loaded<T>(val rows: List<T>) : LibraryLookup<T>

    data object Unreadable : LibraryLookup<Nothing>
}

fun categoryGlyph(category: String): Glyph = if (category.equals("gym", ignoreCase = true)) Glyph.Barbell else Glyph.Rings

fun categoryLabel(category: String): String = category.replaceFirstChar { it.uppercase() }

fun exerciseDetails(exercise: Exercise): String =
    listOfNotNull(exercise.category, exercise.muscleGroup, exercise.equipment).joinToString(separator = " · ")

fun exerciseRefusalMessage(problem: SyncProblem): String =
    when (problem) {
        SyncProblem.NAME_TAKEN -> "OpenHome already has an Exercise with this name. Tap to rename or use it."
        else -> "OpenHome refused this Exercise. Tap to check its details."
    }

@Composable
fun <T> ExerciseBrowser(
    title: String,
    lookup: LibraryLookup<T>,
    exerciseOf: (T) -> Exercise,
    onCreate: ((String) -> Unit)?,
    row: @Composable (T) -> Unit,
) {
    var query by rememberSaveable { mutableStateOf("") }
    var category by rememberSaveable { mutableStateOf<String?>(null) }
    var muscleGroup by rememberSaveable { mutableStateOf<String?>(null) }
    val filter = ExerciseFilter(query, category, muscleGroup)
    val all = (lookup as? LibraryLookup.Loaded)?.rows.orEmpty().map(exerciseOf)

    val focus = LocalFocusManager.current
    val matches = (lookup as? LibraryLookup.Loaded)?.rows.orEmpty().filter { filter.matches(exerciseOf(it)) }
    val count = if (filter.isActive) "${matches.size} of ${all.size}" else pluralize(all.size, "exercise")
    Column(Modifier.fillMaxSize().imePadding()) {
        ScreenHeader(title = title, subtitle = count.takeIf { lookup is LibraryLookup.Loaded }) {
            if (onCreate != null) {
                ActionButton(Glyph.Plus, "Create Exercise", { onCreate(query.trim()) }, label = "New", compact = true)
            }
        }
        FormField(
            value = query,
            onValueChange = { query = it },
            label = "Search Exercises",
            glyph = Glyph.Search,
            hint = "Name, muscle or equipment",
            modifier = Modifier.fillMaxWidth().padding(horizontal = ScreenMargin),
            capitalization = KeyboardCapitalization.None,
            imeAction = ImeAction.Done,
            onDone = { focus.clearFocus() },
            trailing = {
                if (query.isNotEmpty()) GlyphKey(Glyph.Close, "Clear search", { query = "" }, size = 48.dp, tone = KeyTone.Quiet)
            },
        )
        LazyColumn(
            modifier = Modifier.weight(1f).fillMaxWidth(),
            contentPadding = PaddingValues(bottom = 16.dp),
        ) {
            item(key = "filters") {
                Row(
                    Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = ScreenMargin, vertical = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    EXERCISE_CATEGORIES.forEach { option ->
                        val checked = option.equals(category, ignoreCase = true)
                        Choice(
                            categoryLabel(option), checked, { category = if (checked) null else option },
                            glyph = categoryGlyph(option),
                        )
                    }
                    all.muscleGroups().forEach { option ->
                        val checked = option.equals(muscleGroup, ignoreCase = true)
                        Choice(option, checked, { muscleGroup = if (checked) null else option })
                    }
                }
            }
            when {
                lookup == LibraryLookup.Loading -> Unit
                lookup == LibraryLookup.Unreadable ->
                    item {
                        EmptyState(
                            title = "Can't read your Library",
                            message = "Nothing was lost. Close and reopen the app to try again.",
                            glyph = Glyph.Warn,
                            isError = true,
                        )
                    }
                all.isEmpty() ->
                    item {
                        EmptyState(
                            title = "No Exercises yet",
                            message = if (onCreate != null) "Tap New to create one, even offline." else "Create one in the Library, even without a connection.",
                            glyph = Glyph.Stack,
                        )
                    }
                matches.isEmpty() ->
                    item {
                        EmptyState(
                            title = "No matching Exercises",
                            message = if (onCreate != null) "Try another search or tap New to create it." else "Try a different search, or create it in the Library.",
                            glyph = Glyph.Search,
                        ) {
                            ActionButton(
                                Glyph.Close, "Clear search and filters",
                                {
                                    query = ""
                                    category = null
                                    muscleGroup = null
                                    focus.clearFocus()
                                },
                                tone = KeyTone.Raised,
                                compact = true,
                            )
                        }
                    }
                else -> items(matches, key = { exerciseOf(it).id }) { match -> row(match) }
            }
        }
    }
}

@Composable
fun ExerciseRow(
    exercise: Exercise,
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    onClickLabel: String,
    actionGlyph: Glyph,
    below: @Composable () -> Unit = {},
) {
    val tappable =
        if (onClick != null) Modifier.key(onClickLabel, onClick, shape = PanelShape, depth = 0.98f) else Modifier
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .padding(horizontal = ScreenMargin)
                .then(tappable)
                .heightIn(min = 68.dp)
                .padding(vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        val gym = exercise.category.equals("gym", ignoreCase = true)
        Box(
            Modifier.size(44.dp).background(if (gym) Palette.Pine else Palette.Iris, FieldShape),
            contentAlignment = Alignment.Center,
        ) {
            GlyphIcon(categoryGlyph(exercise.category), tint = if (gym) Palette.Mint else Palette.Lilac, size = 24.dp)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(exercise.name, style = Type.Name, color = Palette.Ink)
            Text(exerciseDetails(exercise), style = Type.Caption, color = Palette.Muted)
            below()
        }
        if (onClick != null) {
            GlyphIcon(actionGlyph, tint = if (actionGlyph == Glyph.Plus) Palette.Sun else Palette.Alarm, size = 22.dp)
        }
    }
    HorizontalDivider(Modifier.padding(horizontal = ScreenMargin), color = Palette.Panel)
}
