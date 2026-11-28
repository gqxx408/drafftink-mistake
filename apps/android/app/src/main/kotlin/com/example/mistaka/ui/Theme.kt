package com.example.mistaka.ui

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** 与移动端 HTML 原型 :root / html[data-theme=dark] 一一对应。 */
data class AppColors(
    val bg: Color,
    val surface: Color,
    val surface2: Color,
    val surface3: Color,
    val line: Color,
    val line2: Color,
    val text: Color,
    val text2: Color,
    val text3: Color,
    val primary: Color,
    val primary2: Color,
    val primarySoft: Color,
    val success: Color,
    val successSoft: Color,
    val warn: Color,
    val warnSoft: Color,
    val danger: Color,
    val dangerSoft: Color,
    val info: Color,
    val infoSoft: Color,
)

val LightAppColors = AppColors(
    bg = Color(0xFFF4F6FB),
    surface = Color(0xFFFFFFFF),
    surface2 = Color(0xFFF8F9FD),
    surface3 = Color(0xFFEFF2F9),
    line = Color(0xFFE7EBF3),
    line2 = Color(0xFFDFE4EE),
    text = Color(0xFF1B2233),
    text2 = Color(0xFF5D6679),
    text3 = Color(0xFF98A1B4),
    primary = Color(0xFF5B5BD6),
    primary2 = Color(0xFF8A6CF5),
    primarySoft = Color(0xFFEEF0FF),
    success = Color(0xFF16A97A),
    successSoft = Color(0xFFE7F7F0),
    warn = Color(0xFFE39B32),
    warnSoft = Color(0xFFFDF3E3),
    danger = Color(0xFFE05C5C),
    dangerSoft = Color(0xFFFDECEC),
    info = Color(0xFF3B8FD9),
    infoSoft = Color(0xFFE9F3FC),
)

val DarkAppColors = AppColors(
    bg = Color(0xFF0E111B),
    surface = Color(0xFF191D2B),
    surface2 = Color(0xFF202534),
    surface3 = Color(0xFF272D3E),
    line = Color(0xFF2C3244),
    line2 = Color(0xFF373E53),
    text = Color(0xFFEEF1F8),
    text2 = Color(0xFFAAB2C6),
    text3 = Color(0xFF707A94),
    primary = Color(0xFF8B8BF2),
    primary2 = Color(0xFFAD94FF),
    primarySoft = Color(0xFF2A2B4A),
    success = Color(0xFF3CC79B),
    successSoft = Color(0xFF173A30),
    warn = Color(0xFFF0B65C),
    warnSoft = Color(0xFF3A2F1C),
    danger = Color(0xFFF07B7B),
    dangerSoft = Color(0xFF3D2226),
    info = Color(0xFF68ADEE),
    infoSoft = Color(0xFF1C3349),
)

val LocalAppColors = compositionLocalOf { LightAppColors }

@Composable
fun MistakaTheme(
    dark: Boolean,
    content: @Composable () -> Unit,
) {
    val c = if (dark) DarkAppColors else LightAppColors
    val scheme = if (dark) {
        darkColorScheme(
            primary = c.primary,
            secondary = c.primary2,
            background = c.bg,
            surface = c.surface,
            onPrimary = Color.White,
            onBackground = c.text,
            onSurface = c.text,
            surfaceVariant = c.surface2,
            outline = c.line2,
            error = c.danger,
        )
    } else {
        lightColorScheme(
            primary = c.primary,
            secondary = c.primary2,
            background = c.bg,
            surface = c.surface,
            onPrimary = Color.White,
            onBackground = c.text,
            onSurface = c.text,
            surfaceVariant = c.surface2,
            outline = c.line2,
            error = c.danger,
        )
    }
    CompositionLocalProvider(LocalAppColors provides c) {
        MaterialTheme(
            colorScheme = scheme,
            shapes = Shapes(
                small = RoundedCornerShape(9.dp),
                medium = RoundedCornerShape(14.dp),
                large = RoundedCornerShape(18.dp),
            ),
            typography = Typography(
                bodyMedium = TextStyle(color = c.text, fontSize = 13.sp),
                titleLarge = TextStyle(color = c.text, fontSize = 22.sp, fontWeight = FontWeight.ExtraBold),
                titleMedium = TextStyle(color = c.text, fontSize = 16.sp, fontWeight = FontWeight.Bold),
                labelLarge = TextStyle(color = c.text, fontSize = 13.sp, fontWeight = FontWeight.Bold),
            ),
            content = content,
        )
    }
}
