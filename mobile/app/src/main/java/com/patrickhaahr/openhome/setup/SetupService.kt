package com.patrickhaahr.openhome.setup

import androidx.room.withTransaction
import com.patrickhaahr.openhome.api.ApiFailure
import com.patrickhaahr.openhome.api.ApiFitnessSnapshot
import com.patrickhaahr.openhome.api.OpenHomeApi
import com.patrickhaahr.openhome.fitness.LoggedEntry
import com.patrickhaahr.openhome.fitness.storeEntries
import com.patrickhaahr.openhome.storage.BodyWeightEntity
import com.patrickhaahr.openhome.storage.ExerciseEntity
import com.patrickhaahr.openhome.storage.OpenHomeDatabase
import com.patrickhaahr.openhome.storage.ProfileEntity
import com.patrickhaahr.openhome.storage.SetupStateEntity
import com.patrickhaahr.openhome.storage.SetupStatus
import com.patrickhaahr.openhome.storage.WorkoutEntity
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient

private const val WORKOUT_BATCH_SIZE = 100

sealed interface SetupState {
    data object NotStarted : SetupState

    data class Interrupted(val baseUrl: String) : SetupState

    data object Complete : SetupState
}

sealed interface SetupProgress {
    data object CheckingConnection : SetupProgress

    data object Downloading : SetupProgress

    data object Saving : SetupProgress
}

data class SavedConnection(val baseUrl: String, val apiKeyAvailable: Boolean)

class SetupService(
    private val database: OpenHomeDatabase,
    private val cipher: ApiKeyCipher,
    private val httpClient: OkHttpClient,
) {
    private val setupDao = database.setupDao()
    private val fitnessDao = database.fitnessDao()

    fun observeState(): Flow<SetupState> =
        setupDao.observe().map { row ->
            when (row?.status) {
                null -> SetupState.NotStarted
                SetupStatus.DOWNLOADING -> SetupState.Interrupted(row.baseUrl)
                SetupStatus.COMPLETE -> SetupState.Complete
            }
        }

    suspend fun savedConnection(): SavedConnection? {
        val row = completedSetup() ?: return null
        return SavedConnection(row.baseUrl, apiKeyAvailable = openApiKey(row) != null)
    }

    suspend fun connection(): Connection? {
        val row = completedSetup() ?: return null
        val apiKey = openApiKey(row) ?: return null
        val baseUrl = row.baseUrl.toHttpUrlOrNull() ?: return null
        return Connection(baseUrl, apiKey)
    }

    private suspend fun completedSetup(): SetupStateEntity? =
        setupDao.observe().first()?.takeIf { it.status == SetupStatus.COMPLETE }

    private fun openApiKey(row: SetupStateEntity): String? {
        val ciphertext = row.apiKeyCiphertext
        val iv = row.apiKeyIv
        return if (ciphertext != null && iv != null) cipher.open(SealedApiKey(ciphertext, iv)) else null
    }

    suspend fun run(connection: Connection, onProgress: (SetupProgress) -> Unit) {
        val api = OpenHomeApi(connection.baseUrl, connection.apiKey, httpClient)

        onProgress(SetupProgress.CheckingConnection)
        api.checkConnection()

        val baseUrl = connection.baseUrl.toString().trimEnd('/')
        setupDao.save(
            SetupStateEntity(
                status = SetupStatus.DOWNLOADING,
                baseUrl = baseUrl,
                apiKeyCiphertext = null,
                apiKeyIv = null,
            ),
        )

        onProgress(SetupProgress.Downloading)
        val snapshot = api.fitnessSnapshot()

        onProgress(SetupProgress.Saving)
        val sealed = cipher.seal(connection.apiKey)
        database.withTransaction {
            storeDownload(snapshot)
            setupDao.save(
                SetupStateEntity(
                    status = SetupStatus.COMPLETE,
                    baseUrl = baseUrl,
                    apiKeyCiphertext = sealed.ciphertext,
                    apiKeyIv = sealed.iv,
                ),
            )
        }
    }

    private suspend fun storeDownload(snapshot: ApiFitnessSnapshot) {
        val (exercises, workouts, bodyWeight, profile) = snapshot
        val exerciseIds =
            fitnessDao.insertExercises(
                exercises.map { ExerciseEntity(serverId = it.id, name = it.name, category = it.category, muscleGroup = it.muscleGroup, equipment = it.equipment) },
            )
        val localIds = exercises.map { it.id }.zip(exerciseIds).toMap()

        for (batch in workouts.asReversed().chunked(WORKOUT_BATCH_SIZE)) {
            val workoutIds =
                fitnessDao.insertWorkouts(
                    batch.map {
                        WorkoutEntity(serverId = it.id, date = it.date, name = it.name, notes = it.notes, clientRevision = it.clientRevision)
                    },
                )
            fitnessDao.storeEntries(
                batch.flatMapIndexed { index, workout ->
                    workout.exercises.map { entry ->
                        val exerciseId = localIds[entry.exercise.id] ?: throw ApiFailure.UnreadableResponse()
                        workoutIds[index] to LoggedEntry(exerciseId, entry.orderIndex, entry.sets, entry.notes)
                    }
                },
            )
        }

        fitnessDao.insertBodyWeight(bodyWeight.map { BodyWeightEntity(it.date, it.weightKg) })
        fitnessDao.insertProfile(
            ProfileEntity(
                heightCm = profile.heightCm,
                sex = profile.sex,
                hrMaxBpm = profile.hrMaxBpm,
                birthDate = profile.birthDate,
                clientRevision = profile.clientRevision,
            ),
        )
    }
}
