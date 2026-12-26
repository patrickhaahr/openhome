package com.patrickhaahr.openhome.phone

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.os.Build
import android.os.CombinedVibration
import android.os.VibrationAttributes
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import androidx.core.content.edit

private const val DEADLINE = "deadline"
private const val LAST_RUNG = "last_rung"
private const val NEVER = 0L
private const val LATEST_RING_MILLIS = 60_000L
private const val NO_REPEAT = -1
private val VIBRATION_PATTERN = longArrayOf(0, 400, 200, 400)

internal class RestAlarm(private val context: Context) {
    private val manager = context.getSystemService(AlarmManager::class.java)

    fun ringAt(deadline: Long) {
        val ring = pendingIntent(deadline)
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S || manager.canScheduleExactAlarms()) {
            manager.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, deadline, ring)
        } else {
            manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, deadline, ring)
        }
    }

    fun silence() = manager.cancel(pendingIntent(NEVER))

    private fun pendingIntent(deadline: Long): PendingIntent =
        PendingIntent.getBroadcast(
            context,
            0,
            Intent(context, RestAlarmReceiver::class.java).putExtra(DEADLINE, deadline),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
}

class RestAlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val deadline = intent.getLongExtra(DEADLINE, NEVER)
        val late = System.currentTimeMillis() - deadline
        val memory = context.getSharedPreferences("rest_alarm", Context.MODE_PRIVATE)
        when {
            late < 0 -> RestAlarm(context).ringAt(deadline)
            late > LATEST_RING_MILLIS || memory.getLong(LAST_RUNG, NEVER) == deadline -> Unit
            else -> {
                memory.edit { putLong(LAST_RUNG, deadline) }
                vibrateAsAlarm(context)
            }
        }
    }
}

private fun vibrateAsAlarm(context: Context) {
    val effect = VibrationEffect.createWaveform(VIBRATION_PATTERN, NO_REPEAT)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        val attributes = VibrationAttributes.Builder().setUsage(VibrationAttributes.USAGE_ALARM).build()
        context.getSystemService(VibratorManager::class.java).vibrate(CombinedVibration.createParallel(effect), attributes)
    } else {
        val attributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).build()
        context.getSystemService(Vibrator::class.java).vibrate(effect, attributes)
    }
}
