package com.patrickhaahr.openhome.fitness

import com.patrickhaahr.openhome.api.ApiSet
import com.patrickhaahr.openhome.storage.FitnessDao
import com.patrickhaahr.openhome.storage.WorkoutEntryEntity
import com.patrickhaahr.openhome.storage.WorkoutSetEntity
import kotlinx.serialization.Serializable

@Serializable
data class LoggedEntry(
    val localExerciseId: Long,
    val orderIndex: Long,
    val sets: List<ApiSet>,
    val notes: String? = null,
)

internal fun SetCheck.Valid.toApiSet(index: Int, notes: String? = null) =
    ApiSet(
        setNumber = index + 1L,
        reps = reps,
        weightKg = addedWeightKg,
        durationSeconds = durationSeconds,
        rpe = rpe,
        notes = notes,
    )

internal suspend fun FitnessDao.storeEntries(rows: List<Pair<Long, LoggedEntry>>) {
    if (rows.isEmpty()) return
    val ids =
        insertEntries(
            rows.map { (workoutId, entry) ->
                WorkoutEntryEntity(
                    workoutId = workoutId,
                    exerciseId = entry.localExerciseId,
                    orderIndex = entry.orderIndex,
                    notes = entry.notes,
                )
            },
        )
    insertSets(
        rows.flatMapIndexed { index, (_, entry) ->
            entry.sets.map { set ->
                WorkoutSetEntity(
                    entryId = ids[index],
                    setNumber = set.setNumber,
                    reps = set.reps,
                    weightKg = set.weightKg,
                    durationSeconds = set.durationSeconds,
                    rpe = set.rpe,
                    notes = set.notes,
                )
            }
        },
    )
}
