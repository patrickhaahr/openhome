package com.patrickhaahr.openhome.ui.profile

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import com.patrickhaahr.openhome.fitness.BodyWeight
import com.patrickhaahr.openhome.fitness.FitnessRepository
import com.patrickhaahr.openhome.fitness.Profile
import com.patrickhaahr.openhome.fitness.ProfileRecords
import com.patrickhaahr.openhome.setup.SavedConnection
import com.patrickhaahr.openhome.setup.SetupService
import com.patrickhaahr.openhome.storage.SyncProblem
import com.patrickhaahr.openhome.sync.FitnessSyncStatus
import com.patrickhaahr.openhome.sync.SyncSnapshot
import com.patrickhaahr.openhome.sync.SyncStatus
import com.patrickhaahr.openhome.ui.Panel
import com.patrickhaahr.openhome.ui.PanelShape
import com.patrickhaahr.openhome.ui.ScreenHeader
import com.patrickhaahr.openhome.ui.ScreenMargin
import com.patrickhaahr.openhome.ui.SectionTitle
import com.patrickhaahr.openhome.ui.appViewModel
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphIcon
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.formatCentimeters
import com.patrickhaahr.openhome.ui.formatDay
import com.patrickhaahr.openhome.ui.formatKilograms
import com.patrickhaahr.openhome.ui.formatShortDay
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type
import com.patrickhaahr.openhome.ui.workout.SyncStatusLine
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

private const val CHART_POINTS = 60

class ProfileViewModel(
    fitness: FitnessRepository,
    setup: SetupService,
    private val records: ProfileRecords,
    private val syncStatus: FitnessSyncStatus,
    private val saveScope: CoroutineScope,
) : ViewModel() {
    val profile: StateFlow<Profile?> =
        fitness.observeProfile().stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)
    val bodyWeight: StateFlow<List<BodyWeight>?> =
        fitness.observeBodyWeight().stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)
    val connection: StateFlow<SavedConnection?> =
        flow { emit(setup.savedConnection()) }
            .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)
    val sync: StateFlow<SyncSnapshot?> =
        syncStatus.observe().stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

    fun syncNow() {
        saveScope.launch { syncStatus.syncNow() }
    }

    fun useOpenHomesBodyWeight(date: String) {
        saveScope.launch { records.useBodyWeightOnServer(date) }
    }
}

@Composable
fun ProfileRoute(onEdit: () -> Unit, onRecordBodyWeight: () -> Unit) {
    val viewModel =
        appViewModel { ProfileViewModel(it.fitness, it.setup, it.profileRecords, it.syncStatus, it.saveScope) }
    val profile by viewModel.profile.collectAsStateWithLifecycle()
    val bodyWeight by viewModel.bodyWeight.collectAsStateWithLifecycle()
    val connection by viewModel.connection.collectAsStateWithLifecycle()
    val sync by viewModel.sync.collectAsStateWithLifecycle()

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = 24.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        item {
            ScreenHeader(title = "Profile") {
                ActionButton(Glyph.Pencil, "Edit Profile", onEdit, tone = KeyTone.Raised, label = "Edit", compact = true)
            }
            sync?.let { SyncStatusLine(it.profile, Modifier.padding(horizontal = ScreenMargin), viewModel::syncNow) }
        }
        item { WeightHero(bodyWeight.orEmpty(), onRecordBodyWeight) }
        item {
            Panel(Modifier.fillMaxWidth().padding(horizontal = ScreenMargin)) {
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    ProfileValue(Glyph.Ruler, "Height", profile?.heightCm?.let(::formatCentimeters), Modifier.weight(1f))
                    ProfileValue(Glyph.Heart, "Max Heart Rate", profile?.maxHeartRateBpm?.let { "$it bpm" }, Modifier.weight(1f))
                }
                HorizontalDivider(color = Palette.Raised)
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    ProfileValue(Glyph.Person, "Sex", profile?.sex?.replaceFirstChar(Char::uppercase), Modifier.weight(1f))
                    ProfileValue(Glyph.Cake, "Birth date", profile?.birthDate?.let(::formatDay), Modifier.weight(1f))
                }
            }
        }
        item { ConnectionPanel(connection) }
        bodyWeight?.let { entries ->
            if (entries.isNotEmpty()) {
                item {
                    Text("Weight history", style = Type.Name, color = Palette.Ink, modifier = Modifier.padding(start = ScreenMargin, top = 10.dp))
                }
            }
            items(entries, key = { it.date }) { entry ->
                Column(Modifier.padding(horizontal = ScreenMargin)) {
                    Row(Modifier.fillMaxWidth().heightIn(min = 40.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(formatDay(entry.date), style = Type.Body, color = Palette.Muted, modifier = Modifier.weight(1f))
                        Text(formatKilograms(entry.weightKg), style = Type.Name, color = Palette.Ink)
                    }
                    BodyWeightSync(
                        status = sync?.bodyWeight(entry.date) ?: SyncStatus.Synced,
                        refusal = sync?.bodyWeightRefusal(entry.date),
                        onSyncNow = viewModel::syncNow,
                        onUseOpenHomes = { viewModel.useOpenHomesBodyWeight(entry.date) },
                    )
                    HorizontalDivider(color = Palette.Panel)
                }
            }
        }
    }
}

@Composable
private fun WeightHero(entries: List<BodyWeight>, onRecord: () -> Unit) {
    val latest = entries.firstOrNull()
    val wash = Brush.linearGradient(listOf(Palette.Pine, Palette.Panel))
    Column(
        Modifier.fillMaxWidth().padding(horizontal = ScreenMargin).background(wash, PanelShape).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        SectionTitle("Body Weight", Glyph.Scale, Palette.Mint) {
            ActionButton(Glyph.Plus, "Record Body Weight", onRecord, label = "Record", compact = true)
        }
        if (latest == null) {
            Text("No Body Weight recorded yet.", style = Type.Body, color = Palette.Muted)
        } else {
            Text(
                text =
                    buildAnnotatedString {
                        append(formatKilograms(latest.weightKg).removeSuffix(" kg"))
                        withStyle(Type.Figure.toSpanStyle().copy(color = Palette.Mint)) { append(" kg") }
                    },
                style = if (LocalDensity.current.fontScale > 1.3f) Type.Display else Type.Giant,
                color = Palette.Ink,
            )
            if (entries.size > 1) {
                WeightLine(entries.take(CHART_POINTS).asReversed())
            } else {
                Text(formatShortDay(latest.date), style = Type.Label, color = Palette.Muted)
            }
        }
    }
}

@Composable
private fun WeightLine(entries: List<BodyWeight>) {
    val low = entries.minOf { it.weightKg }
    val high = entries.maxOf { it.weightKg }
    val range = "${entries.size} measurements from ${formatKilograms(low)} to ${formatKilograms(high)}"
    Canvas(
        Modifier.fillMaxWidth().height(78.dp).padding(horizontal = 6.dp, vertical = 6.dp).semantics { contentDescription = range },
    ) {
        val step = size.width / entries.lastIndex
        val line = Path()
        val fill = Path()
        var last = Offset.Zero
        repeat(3) { index ->
            val y = size.height * index / 2f
            drawLine(Palette.Ink.copy(alpha = 0.1f), Offset(0f, y), Offset(size.width, y), 1.dp.toPx())
        }
        entries.forEachIndexed { index, point ->
            val ratio = if (high == low) 0.5f else ((point.weightKg - low) / (high - low)).toFloat()
            last = Offset(index * step, size.height * (1f - ratio))
            if (index == 0) line.moveTo(last.x, last.y) else line.lineTo(last.x, last.y)
        }
        fill.addPath(line)
        fill.lineTo(size.width, size.height)
        fill.lineTo(0f, size.height)
        fill.close()
        drawPath(fill, Brush.verticalGradient(listOf(Palette.Mint.copy(alpha = 0.25f), Palette.Mint.copy(alpha = 0f))))
        drawPath(line, Palette.Mint, style = Stroke(2.5.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
        drawCircle(Palette.Mint, radius = 4.dp.toPx(), center = last)
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(formatShortDay(entries.first().date), style = Type.Small, color = Palette.Muted)
        Text("Last ${entries.size} entries", style = Type.Small, color = Palette.Muted)
        Text(formatShortDay(entries.last().date), style = Type.Small, color = Palette.Muted)
    }
}

@Composable
private fun ConnectionPanel(connection: SavedConnection?) {
    Panel(Modifier.fillMaxWidth().padding(horizontal = ScreenMargin), arrangement = Arrangement.spacedBy(8.dp)) {
        SectionTitle("Connection", Glyph.Globe, Palette.Lilac)
        Text(connection?.baseUrl ?: "–", style = Type.Body, color = Palette.Ink)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val label = when (connection?.apiKeyAvailable) {
                true -> "Saved on this device"
                false -> "Needs to be entered again"
                null -> "Not set"
            }
            GlyphIcon(Glyph.Key, tint = if (connection?.apiKeyAvailable == true) Palette.Mint else Palette.Alarm, size = 17.dp)
            Text("API Key", style = Type.Label, color = Palette.Ink)
            Text(label, style = Type.Caption, color = Palette.Muted)
        }
    }
}

@Composable
private fun BodyWeightSync(status: SyncStatus, refusal: SyncProblem?, onSyncNow: () -> Unit, onUseOpenHomes: () -> Unit) {
    when {
        refusal == SyncProblem.DATE_TAKEN -> {
            Text(
                text = "OpenHome already has a Body Weight for this date, so this one isn't synced.",
                style = Type.Caption,
                color = Palette.Alarm,
            )
            ActionButton(
                Glyph.Download, "Use OpenHome's", onUseOpenHomes,
                modifier = Modifier.padding(vertical = 8.dp), tone = KeyTone.Raised, compact = true,
            )
        }
        status != SyncStatus.Synced -> SyncStatusLine(status, onSyncNow = onSyncNow)
    }
}

@Composable
private fun ProfileValue(glyph: Glyph, label: String, value: String?, modifier: Modifier) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            GlyphIcon(glyph, tint = Palette.Lilac, size = 17.dp)
            Text(label, style = Type.Small, color = Palette.Muted)
        }
        Text(value ?: "Not set", style = Type.Name, color = if (value == null) Palette.Faint else Palette.Ink)
    }
}
