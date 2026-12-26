package com.patrickhaahr.openhome.phone

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.util.Log
import java.util.concurrent.atomic.AtomicReference
import kotlin.coroutines.coroutineContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.cancelChildren
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

private const val JOB_ID = 1
private const val RETRY_BACKOFF_MILLIS = 30_000L

internal enum class Outcome {
    DELIVERED,
    WORK_REMAINS,
}

internal class Delivery(private val context: Context) {
    private sealed interface Owner {
        data object Nobody : Owner

        data object Screen : Owner

        class Worker(val run: Job) : Owner
    }

    private val jobs = context.getSystemService(JobScheduler::class.java)
    private val owner = AtomicReference<Owner>(Owner.Nobody)
    private val handovers = Mutex()

    suspend fun stopForScreen() =
        handovers.withLock {
            val before = owner.getAndSet(Owner.Screen)
            planAfresh()
            if (before is Owner.Worker) before.run.cancelAndJoin()
        }

    suspend fun takeOverFromScreen(hasWork: Boolean) =
        handovers.withLock {
            owner.compareAndSet(Owner.Screen, Owner.Nobody)
            if (hasWork) planAfresh() else jobs.cancel(JOB_ID)
        }

    suspend fun runUnlessScreen(work: suspend () -> Outcome): Outcome =
        coroutineScope {
            val run = async(start = CoroutineStart.LAZY) { work() }
            val worker = Owner.Worker(run)
            if (!owner.compareAndSet(Owner.Nobody, worker)) run.cancel()
            try {
                run.await()
            } catch (_: CancellationException) {
                coroutineContext.ensureActive()
                Outcome.WORK_REMAINS
            } finally {
                owner.compareAndSet(worker, Owner.Nobody)
            }
        }

    private fun planAfresh() {
        val wifi =
            NetworkRequest.Builder()
                .addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
                .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                .removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)
                .build()
        jobs.schedule(
            JobInfo.Builder(JOB_ID, ComponentName(context, DeliveryJob::class.java))
                .setRequiredNetwork(wifi)
                .setBackoffCriteria(RETRY_BACKOFF_MILLIS, JobInfo.BACKOFF_POLICY_LINEAR)
                .setPersisted(true)
                .build(),
        )
    }
}

class DeliveryJob : JobService() {
    private val runs =
        CoroutineScope(
            SupervisorJob() + Dispatchers.Default +
                CoroutineExceptionHandler { _, failure -> Log.e("DeliveryJob", "The app failed without a screen", failure) },
        )

    override fun onStartJob(job: JobParameters): Boolean {
        if (!MachineCode.isLoaded()) return false
        val phone = Phone.of(this)
        runs.launch {
            var workRemains = false
            try {
                workRemains = phone.delivery.runUnlessScreen { deliverWithoutScreen(phone) } == Outcome.WORK_REMAINS
            } finally {
                jobFinished(job, workRemains)
            }
        }
        return true
    }

    override fun onStopJob(job: JobParameters): Boolean {
        runs.coroutineContext.cancelChildren()
        return true
    }
}
