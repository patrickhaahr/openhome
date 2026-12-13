package com.patrickhaahr.openhome.ui.design

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.scale
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.patrickhaahr.openhome.R

@Composable
fun OpenHomeMark(modifier: Modifier) {
    Image(
        painterResource(R.drawable.ic_launcher_foreground),
        contentDescription = null,
        modifier = modifier.clipToBounds().scale(1.95f),
    )
}

@Composable
fun Valley(modifier: Modifier = Modifier, maxHeight: Dp = 226.dp) {
    Image(
        painterResource(R.drawable.valley),
        contentDescription = null,
        contentScale = ContentScale.Crop,
        modifier = modifier.fillMaxWidth().heightIn(max = maxHeight),
    )
}
