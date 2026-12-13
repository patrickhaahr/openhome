package com.patrickhaahr.openhome.ui

import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDefaults
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.SelectableDates
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.theme.Palette
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DayPicker(
    date: String?,
    onChosen: (LocalDate) -> Unit,
    onDismiss: () -> Unit,
    earliest: LocalDate = LocalDate.MIN,
    latest: LocalDate? = null,
) {
    val lastDay = remember(latest) { latest ?: LocalDate.now() }
    val state =
        rememberDatePickerState(
            initialSelectedDateMillis = date?.let { LocalDate.parse(it).atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli() },
            selectableDates =
                object : SelectableDates {
                    override fun isSelectableDate(utcTimeMillis: Long) = utcTimeMillis.toUtcDay() in earliest..lastDay

                    override fun isSelectableYear(year: Int) = year in earliest.year..lastDay.year
                },
        )
    DatePickerDialog(
        onDismissRequest = onDismiss,
        confirmButton = {
            ActionButton(
                Glyph.Check,
                "Set date",
                {
                    state.selectedDateMillis?.let { onChosen(it.toUtcDay()) }
                    onDismiss()
                },
                tone = KeyTone.Sun,
                compact = true,
            )
        },
        dismissButton = { ActionButton(Glyph.Close, "Cancel", onDismiss, tone = KeyTone.Quiet, compact = true) },
        colors = DatePickerDefaults.colors(containerColor = Palette.Panel),
    ) {
        DatePicker(state = state, colors = DatePickerDefaults.colors(containerColor = Palette.Panel), title = null, headline = null, showModeToggle = false)
    }
}

private fun Long.toUtcDay(): LocalDate = Instant.ofEpochMilli(this).atZone(ZoneOffset.UTC).toLocalDate()
