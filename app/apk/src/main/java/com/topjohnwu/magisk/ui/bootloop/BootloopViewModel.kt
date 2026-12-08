package com.topjohnwu.magisk.ui.bootloop

import androidx.lifecycle.viewModelScope
import com.topjohnwu.magisk.arch.AsyncLoadViewModel
import com.topjohnwu.magisk.core.ktx.reboot
import com.topjohnwu.magisk.core.model.BootloopReport
import com.topjohnwu.magisk.core.model.guidedOrder
import com.topjohnwu.magisk.core.repository.BootloopRepository
import com.topjohnwu.magisk.core.R as CoreR
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

class BootloopViewModel : AsyncLoadViewModel() {

    data class UiState(
        val loading: Boolean = true,
        val reports: List<BootloopReport> = emptyList(),
        // Modules of the latest report still disabled by the protection, in re-enable order
        val pendingReenable: List<String> = emptyList(),
    )

    private val _uiState = MutableStateFlow(UiState())
    val uiState: StateFlow<UiState> = _uiState.asStateFlow()

    override suspend fun doLoadWork() {
        _uiState.update { it.copy(loading = true) }
        val reports = BootloopRepository.reports()
        // From the markers on disk, so modules disabled by any earlier report are not forgotten
        val culprits = reports.filter { it.culpritIsModule }.map { it.culprit }.toSet()
        val pending = guidedOrder(BootloopRepository.protectedModules(), culprits)
        _uiState.update { UiState(loading = false, reports = reports, pendingReenable = pending) }
    }

    /** Re-enable the next module, then reboot. Only called after the user confirmed. */
    fun reenableNextAndReboot() {
        val next = _uiState.value.pendingReenable.firstOrNull() ?: return
        viewModelScope.launch {
            if (BootloopRepository.reenable(next)) {
                reboot("")
            } else {
                showToast(CoreR.string.failure)
                reload()
            }
        }
    }

    fun save(report: BootloopReport) {
        viewModelScope.launch {
            val text = BootloopRepository.bundle(report.name)
            saveLogFile("lambda_bootloop_${report.name}.txt") { it.write(text) }
        }
    }
}
