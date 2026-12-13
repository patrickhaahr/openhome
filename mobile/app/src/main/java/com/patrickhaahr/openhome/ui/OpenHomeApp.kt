package com.patrickhaahr.openhome.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import com.patrickhaahr.openhome.fitness.RestTimers
import com.patrickhaahr.openhome.setup.SetupService
import com.patrickhaahr.openhome.setup.SetupState
import com.patrickhaahr.openhome.sync.FitnessSyncScheduler
import com.patrickhaahr.openhome.sync.WifiNetworks
import com.patrickhaahr.openhome.ui.setup.SetupRoute
import com.patrickhaahr.openhome.ui.theme.OpenHomeTheme
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

class AppGateViewModel(
    setup: SetupService,
    wifi: WifiNetworks,
    syncScheduler: FitnessSyncScheduler,
    restTimers: RestTimers,
) : ViewModel() {
    val state: StateFlow<SetupState?> =
        setup.observeState().stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

    init {
        viewModelScope.launch { wifi.observeOnWifi().collect { syncScheduler.scheduleIfPending() } }
        viewModelScope.launch { restTimers.syncAlarm() }
    }
}

@Composable
fun OpenHomeApp() {
    OpenHomeTheme {
        val gate = appViewModel { AppGateViewModel(it.setup, it.wifi, it.syncScheduler, it.restTimers) }
        val state by gate.state.collectAsStateWithLifecycle()
        Surface(
            modifier = Modifier.fillMaxSize(),
            color = MaterialTheme.colorScheme.background,
        ) {
            Box(Modifier.fillMaxSize().wrapContentWidth().widthIn(max = 600.dp)) {
                when (val current = state) {
                    null -> Box(Modifier.fillMaxSize())
                    SetupState.Complete -> MainNavigation()
                    is SetupState.Interrupted -> SetupRoute(interruptedBaseUrl = current.baseUrl)
                    SetupState.NotStarted -> SetupRoute(interruptedBaseUrl = null)
                }
            }
        }
    }
}
