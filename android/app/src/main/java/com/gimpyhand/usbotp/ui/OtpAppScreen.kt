package com.gimpyhand.usbotp.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.gimpyhand.usbotp.AppScreen
import com.gimpyhand.usbotp.EntryUi
import com.gimpyhand.usbotp.OtpUiState

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun OtpAppScreen(
    state: OtpUiState,
    onSelectUsb: () -> Unit,
    onPasswordChange: (String) -> Unit,
    onUnlock: () -> Unit,
    onSearchChange: (String) -> Unit,
    onCopy: (String) -> Unit,
    onLock: () -> Unit,
    onDisconnect: () -> Unit,
    onDismissStatus: () -> Unit,
) {
    val snackbarHostState = remember { SnackbarHostState() }

    LaunchedEffect(state.status, state.error) {
        state.status?.let {
            snackbarHostState.showSnackbar(it)
            onDismissStatus()
        }
        state.error?.let {
            snackbarHostState.showSnackbar(it)
        }
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("USB OTP") },
                actions = {
                    when (state.screen) {
                        AppScreen.Main -> {
                            TextButton(onClick = onLock) {
                                Icon(Icons.Default.Lock, contentDescription = null)
                                Text("Lock")
                            }
                        }
                        AppScreen.Unlock -> {
                            TextButton(onClick = onDisconnect) {
                                Text("Disconnect")
                            }
                        }
                        AppScreen.Connect -> {}
                    }
                },
            )
        },
        snackbarHost = { SnackbarHost(snackbarHostState) },
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(horizontal = 16.dp),
        ) {
            when (state.screen) {
                AppScreen.Connect -> ConnectScreen(
                    isBusy = state.isBusy,
                    onSelectUsb = onSelectUsb,
                )
                AppScreen.Unlock -> UnlockScreen(
                    packageLabel = state.packageLabel,
                    password = state.password,
                    isBusy = state.isBusy,
                    onPasswordChange = onPasswordChange,
                    onUnlock = onUnlock,
                )
                AppScreen.Main -> MainScreen(
                    state = state,
                    onSearchChange = onSearchChange,
                    onCopy = onCopy,
                )
            }
        }
    }
}

@Composable
private fun ConnectScreen(isBusy: Boolean, onSelectUsb: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .widthIn(max = 420.dp)
            .padding(top = 32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Top,
    ) {
        Text(
            text = "Connect to your USB OTP folder",
            style = MaterialTheme.typography.titleMedium,
        )
        Spacer(modifier = Modifier.height(8.dp))
        Text(
            text = "Select the usb-otp folder on your USB drive. The app reads vault/vault.enc directly — nothing is saved on the phone.",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(modifier = Modifier.height(24.dp))
        if (isBusy) {
            CircularProgressIndicator()
        } else {
            Button(onClick = onSelectUsb) {
                Text("Choose USB folder")
            }
        }
    }
}

@Composable
private fun UnlockScreen(
    packageLabel: String,
    password: String,
    isBusy: Boolean,
    onPasswordChange: (String) -> Unit,
    onUnlock: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .widthIn(max = 420.dp)
            .padding(top = 32.dp),
    ) {
        Text("Connected: $packageLabel", style = MaterialTheme.typography.bodySmall)
        Spacer(modifier = Modifier.height(16.dp))
        Text("Enter master password to unlock.")
        Spacer(modifier = Modifier.height(12.dp))
        OutlinedTextField(
            value = password,
            onValueChange = onPasswordChange,
            modifier = Modifier.fillMaxWidth(),
            label = { Text("Master password") },
            visualTransformation = PasswordVisualTransformation(),
            singleLine = true,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { onUnlock() }),
        )
        Spacer(modifier = Modifier.height(16.dp))
        Button(
            onClick = onUnlock,
            enabled = !isBusy,
            modifier = Modifier.fillMaxWidth(),
        ) {
            if (isBusy) {
                CircularProgressIndicator(modifier = Modifier.height(18.dp))
            } else {
                Text("Unlock")
            }
        }
    }
}

@Composable
private fun MainScreen(
    state: OtpUiState,
    onSearchChange: (String) -> Unit,
    onCopy: (String) -> Unit,
) {
    Column(modifier = Modifier.fillMaxSize()) {
        OutlinedTextField(
            value = state.search,
            onValueChange = onSearchChange,
            modifier = Modifier.fillMaxWidth(),
            label = { Text("Search") },
            placeholder = { Text("site or account…") },
            singleLine = true,
        )
        Text(
            text = "${state.accountCount} accounts",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(vertical = 8.dp),
        )

        if (state.entries.isEmpty()) {
            Text(
                text = "No matching entries.",
                modifier = Modifier.padding(top = 24.dp),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        } else {
            LazyColumn(
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                items(state.entries, key = { it.entry.id }) { item ->
                    EntryCard(item = item, onCopy = onCopy)
                }
            }
        }
    }
}

@Composable
private fun EntryCard(item: EntryUi, onCopy: (String) -> Unit) {
    Card(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(12.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = item.entry.primaryLabel(),
                        style = MaterialTheme.typography.titleMedium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    item.entry.secondaryLabel()?.let { secondary ->
                        Text(
                            text = secondary,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                item.code?.let { code ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            text = code.code,
                            fontFamily = FontFamily.Monospace,
                            fontSize = 28.sp,
                        )
                        IconButton(onClick = { onCopy(code.code) }) {
                            Icon(Icons.Default.ContentCopy, contentDescription = "Copy")
                        }
                    }
                } ?: Text(
                    text = "Invalid secret",
                    color = MaterialTheme.colorScheme.error,
                )
            }
            item.code?.let { code ->
                Spacer(modifier = Modifier.height(8.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "${code.remainingSeconds}s",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    LinearProgressIndicator(
                        progress = { code.remainingSeconds.toFloat() / code.period.toFloat() },
                        modifier = Modifier
                            .weight(1f)
                            .padding(start = 8.dp),
                    )
                }
            }
        }
    }
}
