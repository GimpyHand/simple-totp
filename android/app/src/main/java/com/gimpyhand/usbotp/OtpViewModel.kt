package com.gimpyhand.usbotp

import android.app.Application
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.net.Uri
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.gimpyhand.usbotp.model.Vault
import com.gimpyhand.usbotp.model.VaultEntry
import com.gimpyhand.usbotp.totp.TotpCode
import com.gimpyhand.usbotp.totp.TotpGenerator
import com.gimpyhand.usbotp.vault.InvalidPasswordException
import com.gimpyhand.usbotp.vault.VaultAccess
import com.gimpyhand.usbotp.vault.VaultMissingException
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.util.Arrays

enum class AppScreen {
    Connect,
    Unlock,
    Main,
}

data class EntryUi(
    val entry: VaultEntry,
    val code: TotpCode?,
)

data class OtpUiState(
    val screen: AppScreen = AppScreen.Connect,
    val packageLabel: String = "",
    val password: String = "",
    val search: String = "",
    val entries: List<EntryUi> = emptyList(),
    val accountCount: Int = 0,
    val error: String? = null,
    val status: String? = null,
    val isBusy: Boolean = false,
)

class OtpViewModel(application: Application) : AndroidViewModel(application) {
    private val vaultAccess = VaultAccess(application)
    private var unlockedVault: Vault? = null
    private var masterPassword: CharArray? = null
    private var tickJob: Job? = null
    private var clipboardClearJob: Job? = null

    private val _uiState = MutableStateFlow(OtpUiState())
    val uiState: StateFlow<OtpUiState> = _uiState.asStateFlow()

    fun onPackageSelected(uri: Uri) {
        viewModelScope.launch {
            _uiState.update { it.copy(isBusy = true, error = null) }
            runCatching {
                vaultAccess.connectPackageRoot(uri)
            }.onSuccess {
                _uiState.update {
                    it.copy(
                        screen = AppScreen.Unlock,
                        packageLabel = vaultAccess.packageLabel(),
                        password = "",
                        isBusy = false,
                        error = null,
                    )
                }
            }.onFailure { error ->
                vaultAccess.disconnect()
                _uiState.update {
                    it.copy(
                        screen = AppScreen.Connect,
                        isBusy = false,
                        error = error.message ?: "Could not open USB folder",
                    )
                }
            }
        }
    }

    fun onPasswordChange(value: String) {
        _uiState.update { it.copy(password = value, error = null) }
    }

    fun onSearchChange(value: String) {
        _uiState.update { it.copy(search = value) }
        if (_uiState.value.screen == AppScreen.Main) {
            refreshCodes()
        }
    }

    fun unlock() {
        val password = _uiState.value.password
        if (password.isEmpty()) {
            _uiState.update { it.copy(error = "Enter master password") }
            return
        }

        viewModelScope.launch {
            _uiState.update { it.copy(isBusy = true, error = null) }
            runCatching {
                vaultAccess.unlock(password)
            }.onSuccess { vault ->
                masterPassword?.fill('\u0000')
                masterPassword = password.toCharArray()
                unlockedVault = vault
                _uiState.update {
                    it.copy(
                        screen = AppScreen.Main,
                        password = "",
                        accountCount = vault.entries.size,
                        isBusy = false,
                        error = null,
                    )
                }
                refreshCodes()
                startTicker()
            }.onFailure { error ->
                _uiState.update {
                    it.copy(
                        isBusy = false,
                        error = when (error) {
                            is InvalidPasswordException -> "Invalid password"
                            is VaultMissingException -> "Vault file missing"
                            else -> error.message ?: "Unlock failed"
                        },
                    )
                }
            }
        }
    }

    fun lock() {
        clearSecrets()
        _uiState.update {
            OtpUiState(
                screen = if (vaultAccess.isConnected) AppScreen.Unlock else AppScreen.Connect,
                packageLabel = vaultAccess.packageLabel(),
            )
        }
    }

    fun disconnect() {
        clearSecrets()
        vaultAccess.disconnect()
        _uiState.value = OtpUiState()
    }

    fun copyCode(code: String) {
        val clipboard = getApplication<Application>()
            .getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clipboard.setPrimaryClip(ClipData.newPlainText("otp", code))
        _uiState.update { it.copy(status = "Copied $code") }

        clipboardClearJob?.cancel()
        clipboardClearJob = viewModelScope.launch {
            delay(30_000)
            if (clipboard.primaryClip?.getItemAt(0)?.text?.toString() == code) {
                clipboard.setPrimaryClip(ClipData.newPlainText("", ""))
            }
        }
    }

    fun clearStatus() {
        _uiState.update { it.copy(status = null) }
    }

    fun checkVaultPresence() {
        if (_uiState.value.screen != AppScreen.Main) return
        if (!vaultAccess.vaultExists()) {
            _uiState.update { it.copy(status = null, error = "Vault removed — locked") }
            lock()
        }
    }

    private fun startTicker() {
        tickJob?.cancel()
        tickJob = viewModelScope.launch {
            while (isActive) {
                delay(1_000)
                if (_uiState.value.screen == AppScreen.Main) {
                    if (!vaultAccess.vaultExists()) {
                        checkVaultPresence()
                    } else {
                        refreshCodes()
                    }
                }
            }
        }
    }

    private fun refreshCodes() {
        val vault = unlockedVault ?: return
        val search = _uiState.value.search
        val entries = vault.entries
            .filter { it.matchesQuery(search) }
            .map { entry ->
                val code = runCatching { TotpGenerator.generateCode(entry) }.getOrNull()
                EntryUi(entry, code)
            }
        _uiState.update { it.copy(entries = entries, accountCount = vault.entries.size) }
    }

    private fun clearSecrets() {
        tickJob?.cancel()
        tickJob = null
        clipboardClearJob?.cancel()
        clipboardClearJob = null
        unlockedVault?.entries?.forEach { entry ->
            Arrays.fill(entry.secret.toCharArray(), '\u0000')
        }
        unlockedVault = null
        masterPassword?.fill('\u0000')
        masterPassword = null
    }

    override fun onCleared() {
        clearSecrets()
        vaultAccess.disconnect()
        super.onCleared()
    }
}
