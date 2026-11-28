package com.example.mistaka

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.viewModels
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Scaffold
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import com.example.mistaka.ui.AppBottomTabs
import com.example.mistaka.ui.BookScreen
import com.example.mistaka.ui.GradeBar
import com.example.mistaka.ui.InboxScreen
import com.example.mistaka.ui.LocalAppColors
import com.example.mistaka.ui.MeScreen
import com.example.mistaka.ui.MistakaTheme
import com.example.mistaka.ui.StatsScreen
import com.example.mistaka.ui.ToastBubble
import com.example.mistaka.ui.TodayScreen
import com.example.mistaka.ui.TopTab
import kotlinx.coroutines.delay

class MainActivity : ComponentActivity() {
    private val vm: AppViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.statusBarColor = if (vm.settings.value.dark) 0xFF0E111B.toInt() else 0xFFF4F6FB.toInt()
        setContent {
            val settings by vm.settings.collectAsState()
            val density = androidx.compose.ui.platform.LocalDensity.current
            CompositionLocalProvider(
                LocalDensity provides Density(
                    density = density.density * settings.fontScale,
                    fontScale = density.fontScale * settings.fontScale,
                ),
            ) {
                MistakaTheme(dark = settings.dark) {
                    AppShell(vm)
                }
            }
        }
    }
}

@Composable
private fun AppShell(vm: AppViewModel) {
    val c = LocalAppColors.current
    var tab by remember { mutableStateOf(TopTab.Today) }
    var inboxOpen by remember { mutableStateOf(false) }
    val due by vm.due.collectAsState()
    val revealed by vm.revealed.collectAsState()
    val message by vm.message.collectAsState()

    Box(modifier = Modifier.fillMaxSize().background(c.bg)) {
        Scaffold(
            containerColor = c.bg,
            bottomBar = {
                when {
                    inboxOpen -> Unit
                    tab == TopTab.Today && revealed && due.isNotEmpty() ->
                        GradeBar(onGrade = { vm.gradeCurrent(it) })
                    else -> AppBottomTabs(
                        selected = tab,
                        dueCount = due.size,
                        onSelect = { selected -> tab = selected },
                        onAdd = { inboxOpen = true },
                    )
                }
            },
        ) { padding ->
            Box(modifier = Modifier.fillMaxSize().padding(padding)) {
                when {
                    inboxOpen -> InboxScreen(vm, onDone = { inboxOpen = false })
                    tab == TopTab.Today -> TodayScreen(vm, onOpenMe = { tab = TopTab.Me })
                    tab == TopTab.Book -> BookScreen(
                        vm,
                        onEdit = { inboxOpen = true },
                        onGoToday = { tab = TopTab.Today },
                    )
                    tab == TopTab.Stats -> StatsScreen(vm)
                    tab == TopTab.Me -> MeScreen(vm)
                }
            }
        }

        message?.let { text ->
            ToastBubble(text)
            LaunchedEffect(text) {
                delay(2600)
                vm.clearMessage()
            }
        }
    }
}
