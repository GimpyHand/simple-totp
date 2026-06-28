package com.gimpyhand.usbotp.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

private val DarkColors = darkColorScheme(
    primary = Color(0xFF7DD3A0),
    onPrimary = Color(0xFF00391F),
    surface = Color(0xFF121416),
    onSurface = Color(0xFFE2E4E6),
)

private val LightColors = lightColorScheme(
    primary = Color(0xFF1B6B43),
    onPrimary = Color.White,
)

@Composable
fun UsbOtpTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = if (isSystemInDarkTheme()) DarkColors else LightColors,
        content = content,
    )
}
