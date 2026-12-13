package com.patrickhaahr.openhome.ui.workout

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.patrickhaahr.openhome.storage.SyncProblem
import com.patrickhaahr.openhome.sync.SyncStatus
import com.patrickhaahr.openhome.ui.design.ActionButton
import com.patrickhaahr.openhome.ui.design.Glyph
import com.patrickhaahr.openhome.ui.design.GlyphIcon
import com.patrickhaahr.openhome.ui.design.KeyTone
import com.patrickhaahr.openhome.ui.theme.Palette
import com.patrickhaahr.openhome.ui.theme.Type

@Composable
fun SyncStatusLine(status: SyncStatus, modifier: Modifier = Modifier, onSyncNow: (() -> Unit)? = null) {
    val color = when {
        status.needsTheUser() -> Palette.Alarm
        status == SyncStatus.Synced -> Palette.Mint
        status is SyncStatus.Retrying -> Palette.Sun
        else -> Palette.Muted
    }
    val label = status.label()
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        GlyphIcon(status.glyph(), tint = color, size = 17.dp)
        Text(
            text = label,
            style = Type.Small,
            color = if (status == SyncStatus.Synced) Palette.Muted else color,
            modifier = Modifier.weight(1f, fill = false).semantics { contentDescription = label },
        )
        if (onSyncNow != null && (status is SyncStatus.Retrying || status == SyncStatus.Refused)) {
            ActionButton(Glyph.Refresh, "Sync now", onSyncNow, tone = KeyTone.Raised, compact = true)
        }
    }
}

private fun SyncStatus.glyph(): Glyph =
    when (this) {
        SyncStatus.Synced -> Glyph.CloudDone
        SyncStatus.Syncing -> Glyph.CloudUp
        SyncStatus.WaitingForWifi, SyncStatus.Queued -> Glyph.CloudWait
        SyncStatus.Refused -> Glyph.Warn
        is SyncStatus.Retrying -> if (needsTheUser()) Glyph.Warn else Glyph.CloudWait
    }

private fun SyncStatus.needsTheUser(): Boolean =
    this == SyncStatus.Refused ||
        this is SyncStatus.Retrying &&
        (problem == SyncProblem.UNAUTHORIZED || problem == SyncProblem.API_KEY_UNAVAILABLE)

private fun SyncStatus.label(): String =
    when (this) {
        SyncStatus.Synced -> "Synced with OpenHome"
        SyncStatus.Syncing -> "Syncing with OpenHome"
        SyncStatus.WaitingForWifi -> "Saved on device · Waiting for Wi-Fi"
        SyncStatus.Queued -> "Saved on device · Syncing soon"
        SyncStatus.Refused -> "Saved on device · OpenHome refused this change"
        is SyncStatus.Retrying ->
            when (problem) {
                SyncProblem.UNREACHABLE -> "Saved on device · Can't reach OpenHome, will retry"
                SyncProblem.SERVER_ERROR -> "Saved on device · OpenHome had a problem, will retry"
                SyncProblem.UNAUTHORIZED -> "Saved on device · OpenHome rejected the API Key"
                SyncProblem.API_KEY_UNAVAILABLE -> "Saved on device · The saved API Key can't be read"
                SyncProblem.EXERCISE_NOT_SYNCED -> "Saved on device · Waiting for its Exercise to sync"
                SyncProblem.WORKOUT_NOT_SYNCED -> "Saved on device · Waiting for this Workout's first sync"
                SyncProblem.REFUSED,
                SyncProblem.NAME_TAKEN,
                SyncProblem.DATE_TAKEN,
                -> "Saved on device · OpenHome refused this change"
            }
    }
