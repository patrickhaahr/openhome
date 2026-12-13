package com.patrickhaahr.openhome.api

import java.io.IOException
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runInterruptible
import kotlinx.serialization.DeserializationStrategy
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.decodeFromStream
import kotlinx.serialization.serializer
import okhttp3.HttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody

private val json = Json {
    ignoreUnknownKeys = true
    classDiscriminator = "mode"
}

private val JSON_MEDIA_TYPE = "application/json".toMediaType()

sealed class ApiFailure(message: String, cause: Throwable? = null) : Exception(message, cause) {
    class Unreachable(cause: IOException) : ApiFailure("Axum API unreachable", cause)

    class Unauthorized : ApiFailure("Axum API rejected the API Key")

    class Rejected(val status: Int) : ApiFailure("Axum API answered HTTP $status")

    class UnreadableResponse(cause: Throwable? = null) : ApiFailure("Unreadable Axum API response", cause)
}

fun newOpenHomeHttpClient(): OkHttpClient =
    OkHttpClient.Builder()
        .connectTimeout(10, TimeUnit.SECONDS)
        .readTimeout(30, TimeUnit.SECONDS)
        .build()

class OpenHomeApi(
    private val baseUrl: HttpUrl,
    private val apiKey: String,
    private val client: OkHttpClient,
) {
    suspend fun checkConnection() {
        val health =
            try {
                get<HealthResponse>("api/health")
            } catch (failure: ApiFailure.Rejected) {
                if (failure.status == 404) throw ApiFailure.UnreadableResponse(failure) else throw failure
            }
        if (health.status != "ok") throw ApiFailure.UnreadableResponse()
    }

    suspend fun backlightStatus(): BacklightStatus = get("api/backlight")

    suspend fun refreshBacklight(): BacklightStatus = send("POST", "api/backlight/refresh", "")

    suspend fun selectBacklight(selection: BacklightSelection): BacklightStatus =
        send("PUT", "api/backlight/selection", json.encodeToString(selection))

    suspend fun automaticBacklight(): BacklightStatus = send("POST", "api/backlight/automatic", "")

    suspend fun updateBacklightBedtime(settings: BacklightBedtimeUpdate): BacklightStatus =
        send("PATCH", "api/backlight/bedtime", json.encodeToString(settings))

    suspend fun saveBacklightProfile(source: BacklightProfileSource): BacklightStatus =
        send("POST", "api/backlight/profile", json.encodeToString(BacklightProfileRequest(source)))

    suspend fun irStatus(): ApiIrStatus = get("api/ir")

    suspend fun sendTvCommand(command: String): ApiIrAcknowledgement =
        send("POST", "api/ir/lgtv", json.encodeToString(ApiIrCommand(command)))

    suspend fun sendSpeakerCommand(command: String): ApiIrAcknowledgement =
        send("POST", "api/ir/edifier", json.encodeToString(ApiIrCommand(command)))

    suspend fun sendLightCommand(command: LightCommand): ApiIrAcknowledgement =
        send("POST", "api/lights/${command.path}", "")

    suspend fun exercises(): List<ApiExercise> = get("api/exercises")

    suspend fun fitnessSnapshot(): ApiFitnessSnapshot = get("api/fitness/snapshot")

    suspend fun createWorkout(workout: ApiWorkoutCreate): ApiWorkoutCreated =
        send("POST", "api/workouts", json.encodeToString(workout))

    suspend fun createExercise(exercise: ApiExerciseCreate): ApiExercise =
        send("POST", "api/exercises", json.encodeToString(exercise))

    suspend fun editWorkout(id: Long, edit: ApiWorkoutEdit): ApiWorkoutCreated =
        send("PATCH", "api/workouts/$id", json.encodeToString(edit))

    suspend fun createBodyWeight(entry: ApiBodyWeightCreate): ApiBodyWeight =
        send("POST", "api/body_weight", json.encodeToString(entry))

    suspend fun editProfile(edit: ApiProfileEdit): ApiProfile =
        send("PATCH", "api/profile", json.encodeToString(edit))

    suspend fun bodyWeightOn(date: String): ApiBodyWeight? =
        get<List<ApiBodyWeight>>("api/body_weight", "from" to date, "to" to date, "limit" to "1").firstOrNull()

    private suspend inline fun <reified T> send(method: String, path: String, body: String): T =
        execute(request(path).method(method, body.toRequestBody(JSON_MEDIA_TYPE)), serializer())

    private suspend inline fun <reified T> get(path: String, vararg query: Pair<String, String>): T =
        execute(request(path, *query), serializer())

    private fun request(path: String, vararg query: Pair<String, String>): Request.Builder {
        val url = baseUrl.newBuilder().addPathSegments(path)
        for ((name, value) in query) url.addQueryParameter(name, value)
        return Request.Builder().url(url.build()).header("Authorization", "Bearer $apiKey")
    }

    @OptIn(ExperimentalSerializationApi::class)
    private suspend fun <T> execute(request: Request.Builder, result: DeserializationStrategy<T>): T =
        runInterruptible(Dispatchers.IO) {
            try {
                client.newCall(request.build()).execute().use { response ->
                    when {
                        response.code == 401 -> throw ApiFailure.Unauthorized()
                        !response.isSuccessful -> throw ApiFailure.Rejected(response.code)
                        else -> json.decodeFromStream(result, response.body.byteStream())
                    }
                }
            } catch (error: SerializationException) {
                throw ApiFailure.UnreadableResponse(error)
            } catch (error: IOException) {
                throw ApiFailure.Unreachable(error)
            }
        }
}
