package com.topjohnwu.magisk.ui.bootloop

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.topjohnwu.magisk.core.model.BootloopReport
import com.topjohnwu.magisk.core.model.reportDisplayTime
import com.topjohnwu.magisk.core.R as CoreR

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BootloopReportsScreen(
    viewModel: BootloopViewModel,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val uiState by viewModel.uiState.collectAsStateWithLifecycle()
    var confirmModule by rememberSaveable { mutableStateOf<String?>(null) }

    Scaffold(
        modifier = modifier,
        topBar = {
            TopAppBar(
                title = { Text(stringResource(CoreR.string.lambda_bootloop_reports_title)) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = null)
                    }
                },
            )
        }
    ) { padding ->
        when {
            uiState.loading -> Box(Modifier.fillMaxSize().padding(padding), Alignment.Center) {
                CircularProgressIndicator()
            }
            uiState.reports.isEmpty() -> Box(Modifier.fillMaxSize().padding(padding), Alignment.Center) {
                Text(stringResource(CoreR.string.lambda_bootloop_no_reports))
            }
            else -> LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(
                    start = 16.dp, end = 16.dp,
                    top = padding.calculateTopPadding() + 12.dp,
                    bottom = padding.calculateBottomPadding() + 12.dp,
                ),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                uiState.pendingReenable.firstOrNull()?.let { next ->
                    item(key = "reenable") {
                        ReenableCard(
                            next = next,
                            remaining = uiState.pendingReenable.size,
                            onReenable = { confirmModule = next },
                        )
                    }
                }
                items(uiState.reports, key = { it.name }) { report ->
                    ReportCard(report = report, onSave = { viewModel.save(report) })
                }
            }
        }
    }

    confirmModule?.let { id ->
        AlertDialog(
            onDismissRequest = { confirmModule = null },
            title = { Text(stringResource(CoreR.string.lambda_bootloop_reenable_title)) },
            text = { Text(stringResource(CoreR.string.lambda_bootloop_reenable_confirm, id)) },
            confirmButton = {
                TextButton(onClick = {
                    confirmModule = null
                    viewModel.reenableNextAndReboot()
                }) { Text(stringResource(CoreR.string.lambda_bootloop_reenable_action)) }
            },
            dismissButton = {
                TextButton(onClick = { confirmModule = null }) {
                    Text(stringResource(android.R.string.cancel))
                }
            },
        )
    }
}

@Composable
private fun ReenableCard(next: String, remaining: Int, onReenable: () -> Unit) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(20.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.secondaryContainer),
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                stringResource(CoreR.string.lambda_bootloop_reenable_title),
                style = MaterialTheme.typography.titleMedium,
            )
            Text(pluralStringResource(CoreR.plurals.lambda_bootloop_reenable_remaining, remaining, remaining))
            Text(stringResource(CoreR.string.lambda_bootloop_reenable_next, next))
            Button(onClick = onReenable) {
                Text(stringResource(CoreR.string.lambda_bootloop_reenable_action))
            }
        }
    }
}

@Composable
private fun ReportCard(report: BootloopReport, onSave: () -> Unit) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(20.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(reportDisplayTime(report.name), style = MaterialTheme.typography.titleMedium)
            Text(
                stringResource(
                    if (report.tier >= 2) CoreR.string.lambda_bootloop_tier2
                    else CoreR.string.lambda_bootloop_tier1
                )
            )
            if (report.reason == "manual") {
                Text(stringResource(CoreR.string.lambda_bootloop_manual))
            }
            Text(
                when (report.culprit) {
                    BootloopReport.CULPRIT_MOUNT -> stringResource(CoreR.string.lambda_bootloop_culprit_mount)
                    BootloopReport.CULPRIT_UNKNOWN -> stringResource(CoreR.string.lambda_bootloop_culprit_unknown)
                    else -> stringResource(CoreR.string.lambda_bootloop_culprit_module, report.culprit)
                },
                style = MaterialTheme.typography.bodyLarge,
            )
            Text(
                pluralStringResource(
                    CoreR.plurals.lambda_bootloop_disabled, report.disabled.size, report.disabled.size
                ) + if (report.disabled.isEmpty()) "" else "\n" + report.disabled.joinToString("\n") { "• $it" }
            )
            if (report.zygiskDisabled) {
                Text(stringResource(CoreR.string.lambda_bootloop_zygisk_disabled))
            }
            if (!report.healthyListPresent) {
                Text(
                    stringResource(CoreR.string.lambda_bootloop_no_healthy_list),
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            OutlinedButton(onClick = onSave) {
                Text(stringResource(CoreR.string.lambda_bootloop_save))
            }
        }
    }
}
