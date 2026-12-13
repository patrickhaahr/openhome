package com.patrickhaahr.openhome.e2e

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.After
import org.junit.Before
import org.junit.Test

class SetupFlowTest {
    private val app = AppDriver()
    private var api: FakeAxum? = null

    @Before
    fun startFromFreshInstall() {
        app.clearAppData()
        app.relaunch()
        app.assertOnSetup()
    }

    @After
    fun stopApi() {
        api?.close()
    }

    private fun serve(fixture: FakeAxum): FakeAxum = fixture.also { api = it }

    @Test
    fun rejectedConnectionsStayOnSetup() {
        val api = serve(FakeAxum())

        app.submitSetup(baseUrl = "not a url", apiKey = API_KEY)
        app.assertVisible("Base URL must start with http:// or https://.")

        app.submitSetup(baseUrl = "http://127.0.0.1:1", apiKey = API_KEY)
        app.assertTextContaining("Couldn't reach OpenHome")

        app.submitSetup(baseUrl = api.baseUrl, apiKey = "wrong-key")
        app.assertVisible("OpenHome rejected that API Key.")
        app.assertAbsent("Last Workout")

        app.relaunch()
        app.assertOnSetup()
    }

    @Test
    fun wholeHistoryAndBodyWeightStayAvailableOfflineAfterRelaunch() {
        val workouts = manyWorkouts(count = 620)
        val api =
            serve(
                FakeAxum(
                    exercises = mapOf(1L to "Pull-Up", 2L to "Planche Hold"),
                    workouts = workouts,
                    bodyWeight = manyBodyWeights(count = 540),
                    profile = FixtureProfile(178.5, "male", 192, "1994-03-17"),
                ),
            )
        app.completeSetup(api)
        assertEquals(listOf("/api/health", "/api/fitness/snapshot"), api.setupReads())
        app.assertVisible("620 Workouts on this device")
        app.assertVisible("2 Exercises in your Library")

        api.close()
        app.relaunch()
        app.assertOnWorkoutTab()
        app.assertAbsent("Connect to OpenHome")

        app.tap("History")
        app.assertVisible("620 Workouts on this device")
        val oldest = workouts.minBy { it.id }
        app.scrollDownUntilVisible(oldest.name!!)
        app.tap(oldest.name!!)
        app.assertVisible("Pull-Up")
        app.assertVisible("8 reps · Bodyweight")
        app.assertVisible("6 reps · +12.5 kg")
        app.assertVisible("RPE 9")
        app.assertVisible("20 s · Bodyweight")

        app.pressBackButton()
        app.pressBackButton()
        app.assertOnWorkoutTab()
        app.tapDescription("Open Profile")
        app.assertVisible("178.5 cm")
        app.assertVisible("Male")
        app.assertVisible("192 bpm")
        app.assertVisible("Saved on this device")
        app.scrollDownUntilVisible("Mon, 1 Jan 2024")
    }

    @Test
    fun failedDownloadSavesNothingAndRetrySucceeds() {
        val workouts = manyWorkouts(count = 101)
        val api = serve(FakeAxum(mapOf(1L to "Pull-Up", 2L to "Planche Hold"), workouts))
        api.failSnapshots()

        app.submitSetup(api.baseUrl, API_KEY)
        app.assertTextContaining("Download stopped, so nothing was saved.")
        app.assertAbsent("Last Workout")

        api.healthy()
        val weight = FixtureBodyWeight(1L, "2024-01-01", 80.0)
        val duplicate = FixtureBodyWeight(2L, "2024-01-01", 81.0)
        api.bodyWeight.addAll(listOf(weight, duplicate))
        app.submitSetup(api.baseUrl, API_KEY)
        app.assertVisible("Couldn't save your data on this device. Nothing was saved. Try again.")
        app.assertAbsent("Last Workout")

        app.relaunch()
        app.assertOnSetup()
        app.assertTextContaining("The last download didn't finish")

        api.bodyWeight.remove(duplicate)
        app.completeSetup(api)
        assertEquals(List(3) { listOf("/api/health", "/api/fitness/snapshot") }.flatten(), api.setupReads())
        app.assertVisible("101 Workouts on this device")
        assertRetriedHistory(101)
        app.pressBackButton()
        app.pressBackButton()
        app.assertOnWorkoutTab()
        app.tapDescription("Open Profile")
        app.scrollDownUntilVisible("80 kg")
    }

    @Test
    fun processKilledDuringDownloadDoesNotCompleteSetup() {
        val api = serve(FakeAxum(mapOf(1L to "Pull-Up", 2L to "Planche Hold"), manyWorkouts(count = 5)))
        val release = api.holdSnapshot()

        app.submitSetup(api.baseUrl, API_KEY)
        api.awaitHeldSnapshotRequest()
        app.assertVisible("Downloading fitness history")

        app.relaunch()
        app.assertOnSetup()
        app.assertTextContaining("The last download didn't finish")

        release.countDown()
        app.completeSetup(api)
        assertEquals(List(2) { listOf("/api/health", "/api/fitness/snapshot") }.flatten(), api.setupReads())
        app.assertVisible("5 Workouts on this device")
        assertRetriedHistory(5)
    }

    @Test
    fun emptyAccountCompletesSetupWithEmptyStates() {
        val api = serve(FakeAxum())

        app.completeSetup(api)
        assertEquals(listOf("/api/health", "/api/fitness/snapshot"), api.setupReads())
        app.assertVisible("No Workouts yet")
        app.assertVisible("0 Workouts on this device")

        app.tap("History")
        app.assertVisible("Workouts you log will appear here.")
        app.pressBackButton()
        app.assertOnWorkoutTab()

        app.tapDescription("Open Profile")
        app.assertVisible("Not set")
        app.assertVisible("No Body Weight recorded yet.")
    }

    private fun assertRetriedHistory(count: Int) {
        app.relaunch()
        app.assertOnWorkoutTab()
        app.assertVisible("$count Workouts on this device")
        app.assertVisible("2 Exercises in your Library")
        app.tap("History")
        app.assertVisible("$count Workouts on this device")
        app.tap("Workout %03d".format(count))
        app.assertVisible("Pull-Up")
        app.assertVisible("8 reps · Bodyweight")
        app.assertVisible("6 reps · +12.5 kg")
        app.assertVisible("20 s · Bodyweight")
    }
}

private fun manyWorkouts(count: Int): List<FixtureWorkout> {
    var date = LocalDate.of(2024, 1, 1)
    return (1..count).map { number ->
        if (number > 501) date = date.plusDays(1)
        FixtureWorkout(
            id = number.toLong(),
            date = date.toString(),
            name = "Workout %03d".format(number),
            entries =
                listOf(
                    FixtureEntry(
                        exerciseId = 1,
                        sets =
                            listOf(
                                FixtureSet(1, reps = 8, rpe = 7),
                                FixtureSet(2, reps = 6, weightKg = 12.5, rpe = 9),
                            ),
                    ),
                    FixtureEntry(exerciseId = 2, sets = listOf(FixtureSet(1, durationSeconds = 20))),
                ),
        )
    }
}

private fun manyBodyWeights(count: Int): List<FixtureBodyWeight> =
    (0 until count).map { day ->
        FixtureBodyWeight(day + 1L, LocalDate.of(2024, 1, 1).plusDays(day.toLong()).toString(), 80.0)
    }
