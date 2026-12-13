package com.patrickhaahr.openhome.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.patrickhaahr.openhome.R

object Palette {
    val Ground = Color(0xFF0D1422)
    val Panel = Color(0xFF192438)
    val Raised = Color(0xFF26344B)
    val Line = Color(0xFF35465E)
    val Ink = Color(0xFFF6F7FC)
    val Muted = Color(0xFFB6C2D6)
    val Faint = Color(0xFF99AAC4)
    val Sun = Color(0xFFFFB484)
    val OnSun = Color(0xFF341C13)
    val Glow = Color(0xFF48332E)
    val Mint = Color(0xFF83E4C6)
    val Pine = Color(0xFF193D40)
    val Lilac = Color(0xFFC0B8FF)
    val Iris = Color(0xFF313351)
    val Alarm = Color(0xFFFF9C9C)
    val AlarmDeep = Color(0xFF462532)
}

val Familjen =
    FontFamily(
        Font(R.font.familjen_regular, FontWeight.Normal),
        Font(R.font.familjen_semibold, FontWeight.SemiBold),
    )

private const val TABULAR = "tnum"

private fun style(size: Int, line: Int, weight: FontWeight = FontWeight.Normal, tracking: Double = 0.0) =
    TextStyle(
        fontFamily = Familjen,
        fontSize = size.sp,
        lineHeight = line.sp,
        fontWeight = weight,
        letterSpacing = tracking.em,
        fontFeatureSettings = TABULAR,
    )

object Type {
    val Giant = style(52, 55, FontWeight.SemiBold, -0.045)
    val Display = style(36, 40, FontWeight.SemiBold, -0.035)
    val Title = style(28, 32, FontWeight.SemiBold, -0.025)
    val Figure = style(22, 26, FontWeight.SemiBold, -0.015)
    val Name = style(17, 22, FontWeight.SemiBold, -0.01)
    val Body = style(16, 22)
    val Label = style(14, 18, FontWeight.SemiBold)
    val Caption = style(14, 19)
    val Small = style(12, 16, FontWeight.SemiBold, 0.015)
    val Kicker = style(12, 16, FontWeight.SemiBold, 0.1)
}

private val OpenHomeColors =
    darkColorScheme(
        primary = Palette.Sun,
        onPrimary = Palette.OnSun,
        primaryContainer = Palette.Glow,
        onPrimaryContainer = Palette.Sun,
        secondary = Palette.Mint,
        onSecondary = Palette.Ground,
        secondaryContainer = Palette.Raised,
        onSecondaryContainer = Palette.Ink,
        tertiary = Palette.Lilac,
        onTertiary = Palette.Ground,
        background = Palette.Ground,
        onBackground = Palette.Ink,
        surface = Palette.Ground,
        onSurface = Palette.Ink,
        surfaceVariant = Palette.Raised,
        onSurfaceVariant = Palette.Muted,
        surfaceContainerLowest = Palette.Ground,
        surfaceContainerLow = Palette.Panel,
        surfaceContainer = Palette.Panel,
        surfaceContainerHigh = Palette.Panel,
        surfaceContainerHighest = Palette.Raised,
        outline = Palette.Faint,
        outlineVariant = Palette.Raised,
        error = Palette.Alarm,
        onError = Palette.OnSun,
        errorContainer = Palette.AlarmDeep,
        onErrorContainer = Palette.Alarm,
    )

private val OpenHomeTypography =
    Typography(
        displaySmall = Type.Display,
        headlineLarge = Type.Display,
        headlineSmall = Type.Title,
        titleLarge = Type.Figure,
        titleMedium = Type.Name,
        titleSmall = Type.Name,
        bodyLarge = Type.Body,
        bodyMedium = Type.Body,
        bodySmall = Type.Small,
        labelLarge = Type.Name,
        labelMedium = Type.Small,
        labelSmall = Type.Small,
    )

private val OpenHomeShapes =
    Shapes(
        extraSmall = RoundedCornerShape(10.dp),
        small = RoundedCornerShape(14.dp),
        medium = RoundedCornerShape(20.dp),
        large = RoundedCornerShape(22.dp),
        extraLarge = RoundedCornerShape(26.dp),
    )

@Composable
fun OpenHomeTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = OpenHomeColors, typography = OpenHomeTypography, shapes = OpenHomeShapes, content = content)
}
