package com.gimpyhand.usbotp

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.gimpyhand.usbotp.ui.OtpAppScreen
import com.gimpyhand.usbotp.ui.theme.UsbOtpTheme

class MainActivity : ComponentActivity() {
    private val viewModel: OtpViewModel by viewModels()

    private val openFolderLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocumentTree(),
    ) { uri ->
        if (uri != null) {
            viewModel.onPackageSelected(uri)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            UsbOtpTheme {
                val state by viewModel.uiState.collectAsStateWithLifecycle()
                OtpAppScreen(
                    state = state,
                    onSelectUsb = { openFolderLauncher.launch(null) },
                    onPasswordChange = viewModel::onPasswordChange,
                    onUnlock = viewModel::unlock,
                    onSearchChange = viewModel::onSearchChange,
                    onCopy = viewModel::copyCode,
                    onLock = viewModel::lock,
                    onDisconnect = viewModel::disconnect,
                    onDismissStatus = viewModel::clearStatus,
                )
            }
        }
    }

    override fun onResume() {
        super.onResume()
        viewModel.checkVaultPresence()
    }
}
