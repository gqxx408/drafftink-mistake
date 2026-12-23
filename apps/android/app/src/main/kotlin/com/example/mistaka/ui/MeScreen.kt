package com.example.mistaka.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.example.mistaka.AppSettings
import com.example.mistaka.AppViewModel
import com.example.mistaka.ImportSummary
import com.example.mistaka.TermInputJson

@Composable
fun MeScreen(vm: AppViewModel) {
    val c = LocalAppColors.current
    val context by vm.context.collectAsState()
    val stats by vm.stats.collectAsState()
    val settings by vm.settings.collectAsState()
    val importSummary by vm.importSummary.collectAsState()
    val appContext = LocalContext.current
    val pickImport = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val name = appContext.contentResolver.query(uri, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cur -> if (cur.moveToFirst()) cur.getString(0) else "" } ?: ""
        val format = if (name.lowercase().endsWith(".csv")) "csv" else "json"
        runCatching {
            val content = appContext.contentResolver.openInputStream(uri)?.use { it.readBytes().toString(Charsets.UTF_8) }.orEmpty()
            vm.importData(content, format, "merge")
        }.onFailure { /* 读取失败由核心提示 */ }
    }
    var showTermDialog by remember { mutableStateOf(false) }
    var showAccountDialog by remember { mutableStateOf(false) }

    Column(modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 18.dp)) {
        AppHeader(eyebrow = "管理", title = "我的", sub = "设置 · 数据 · 关于")

        AppCard {
            Row(modifier = Modifier.padding(17.dp, 16.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(modifier = Modifier.size(52.dp).clip(RoundedCornerShape(17.dp))
                    .background(androidx.compose.ui.graphics.Brush.linearGradient(
                        listOf(Color(0xFFF0A35C), Color(0xFFE2678A)))),
                    contentAlignment = Alignment.Center) {
                    Text((context?.account?.displayName ?: "我").take(2), color = Color.White,
                        fontSize = 17.sp, fontWeight = FontWeight.ExtraBold)
                }
                Spacer(Modifier.width(13.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(context?.account?.displayName ?: "本地用户", color = c.text,
                        fontSize = 15.5.sp, fontWeight = FontWeight.ExtraBold)
                    Text("${context?.term?.name ?: "—"} · 累计 ${stats.total} 道错题",
                        color = c.text3, fontSize = 11.sp)
                    Row(modifier = Modifier.padding(top = 6.dp).clip(RoundedCornerShape(8.dp))
                        .background(c.successSoft).padding(horizontal = 8.dp, vertical = 3.dp)) {
                        Text("◈ 数据仅存本机 · 未联网", color = c.success, fontSize = 10.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }

        SectionTitle("账号与学期", "本地档案 · 数据隔离")
        AppCard {
            Column(modifier = Modifier.padding(12.dp, 15.dp)) {
                Text("切换账号", color = c.text2, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
                Row(modifier = Modifier.padding(top = 8.dp).horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                    (context?.accounts ?: emptyList()).forEach { account ->
                        val active = account.id == context?.account?.id
                        Text(account.displayName, color = if (active) Color.White else c.text2,
                            fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.clip(RoundedCornerShape(10.dp))
                                .background(if (active) c.primary else c.surface3)
                                .clickable { if (!active) vm.switchAccount(account.id) }
                                .padding(horizontal = 12.dp, vertical = 7.dp))
                    }
                }
                OutlinedButton(onClick = { showAccountDialog = true }, modifier = Modifier.padding(top = 10.dp)) {
                    Text("新增账号", fontSize = 11.5.sp)
                }
                Spacer(Modifier.height(14.dp))
                Text("学期列表", color = c.text2, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
                (context?.terms ?: emptyList()).forEach { term ->
                    Row(modifier = Modifier.fillMaxWidth().padding(top = 8.dp)
                        .clip(RoundedCornerShape(11.dp)).background(c.surface2)
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(term.name, color = c.text, fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
                            Text("${term.startDate} → ${term.endDate}", color = c.text3, fontSize = 10.sp)
                        }
                        if (term.id == context?.term?.id) {
                            SoftChip("当前", "mastered")
                        } else {
                            Text("切换", color = c.primary, fontSize = 11.sp, fontWeight = FontWeight.Bold,
                                modifier = Modifier.clickable {
                                    vm.switchContext(context!!.account.id, term.id)
                                })
                        }
                    }
                }
                OutlinedButton(onClick = { showTermDialog = true }, modifier = Modifier.padding(top = 10.dp)) {
                    Text("新增学期", fontSize = 11.5.sp)
                }
            }
        }

        SectionTitle("复习策略", "core/srs.rs")
        AppCard {
            Column {
                SettingRow("◷", "每日新题上限", "当前 ${settings.newLimit} 题，超出顺延次日",
                    trailing = {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text("−", color = c.primary, fontSize = 18.sp,
                                modifier = Modifier.clickable {
                                    vm.updateSettings { it.copy(newLimit = (it.newLimit - 1).coerceAtLeast(1)) }
                                })
                            Spacer(Modifier.width(10.dp))
                            Text("${settings.newLimit}", color = c.text, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                            Spacer(Modifier.width(10.dp))
                            Text("+", color = c.primary, fontSize = 18.sp,
                                modifier = Modifier.clickable {
                                    vm.updateSettings { it.copy(newLimit = (it.newLimit + 1).coerceAtMost(100)) }
                                })
                        }
                    })
                AppSwitchRow("↻", "已掌握低频抽检", "设计文档附录 B 待评审项", settings.masteredCheck) {
                    vm.updateSettings { s -> s.copy(masteredCheck = it) }
                }
                AppSwitchRow("◴", "答错同日重现", "Again 后 10 分钟再次出现", settings.againSameDay) {
                    vm.updateSettings { s -> s.copy(againSameDay = it) }
                }
                AppSwitchRow("♢", "复习提醒", "WorkManager 定时查 listDue()", settings.notify) {
                    vm.updateSettings { s -> s.copy(notify = it) }
                }
            }
        }

        SectionTitle("外观", "与 PC 端同一套语义色")
        AppCard {
            Column {
                AppSwitchRow("◐", "深色模式", "明暗两套语义色，记忆本地偏好", settings.dark) {
                    vm.updateSettings { s -> s.copy(dark = it) }
                }
                SettingRow("Aa", "题干字号", "当前 ${fontLabel(settings.fontScale)}",
                    trailing = {
                        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                            listOf(0.9f, 1f, 1.15f).forEach { scale ->
                                Text(fontLabel(scale), color = if (settings.fontScale == scale) c.primary else c.text3,
                                    fontSize = 10.5.sp, fontWeight = FontWeight.Bold,
                                    modifier = Modifier.clip(RoundedCornerShape(7.dp))
                                        .background(if (settings.fontScale == scale) c.primarySoft else c.surface3)
                                        .clickable { vm.updateSettings { s -> s.copy(fontScale = scale) } }
                                        .padding(horizontal = 6.dp, vertical = 4.dp))
                            }
                        }
                    })
            }
        }

        SectionTitle("数据与隐私", "本地优先 · 无网络权限")
        AppCard {
            Column {
                SettingRow("↧", "导出备份", "mistaka.db · 写入应用私有 exports 目录",
                    onClick = { vm.backup() }, trailing = { Text("›", color = c.text3, fontSize = 18.sp) })
                SettingRow("↥", "导入 JSON / CSV", "自动去重并合并重复错题",
                    onClick = { pickImport.launch(arrayOf("application/json", "text/csv", "text/plain")) },
                    trailing = { Text("›", color = c.text3, fontSize = 18.sp) })
                SettingRow("◈", "网络权限", "AndroidManifest 未声明 INTERNET",
                    trailing = { SoftChip("未申请", "mastered") })
            }
        }

        if (importSummary != null) {
            val s = importSummary!!
            SectionTitle("最近导入", "重复检测由 Rust core 完成")
            AppCard {
                Column(modifier = Modifier.padding(15.dp, 16.dp)) {
                    AboutLine("总计 / 新增 / 重复", "${s.total} / ${s.newCount} / ${s.duplicates}")
                    AboutLine("新增 / 更新 / 跳过", "${s.inserted} / ${s.updated} / ${s.skipped}")
                    AboutLine("新增知识点", "${s.knowledgePointsAdded}")
                }
            }
        }

        SectionTitle("关于", "版本与实现")
        AppCard {
            Column(modifier = Modifier.padding(15.dp, 16.dp)) {
                AboutLine("版本", "v0.1.0 (MVP)")
                AboutLine("核心逻辑", "mistaka-core · Rust")
                AboutLine("移动端", "Kotlin + Jetpack Compose")
                AboutLine("跨端绑定", "UniFFI → libmistaka_ffi.so")
                AboutLine("存储", "SQLite (bundled)")
                Row(modifier = Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    SoftChip("业务逻辑单一来源")
                    SoftChip("本地优先")
                    SoftChip("跨端 SRS 一致")
                }
            }
        }
        Spacer(Modifier.height(20.dp))
    }

    if (showAccountDialog) {
        TextInputDialog(
            title = "新增账号",
            placeholder = "例如：小C",
            onDismiss = { showAccountDialog = false },
            onConfirm = { vm.createAccount(it); showAccountDialog = false },
        )
    }
    if (showTermDialog) {
        TermDialog(
            onDismiss = { showTermDialog = false },
            onConfirm = { name, start, end ->
                vm.createTerm(TermInputJson(name, start, end))
                showTermDialog = false
            },
        )
    }
}

@Composable
private fun AppSwitchRow(
    icon: String,
    title: String,
    subtitle: String,
    checked: Boolean,
    onChange: (Boolean) -> Unit,
) {
    val c = LocalAppColors.current
    SettingRow(icon, title, subtitle, trailing = {
        Switch(
            checked = checked,
            onCheckedChange = onChange,
            colors = SwitchDefaults.colors(checkedThumbColor = Color.White, checkedTrackColor = c.primary),
        )
    })
}

@Composable
private fun AboutLine(label: String, value: String) {
    val c = LocalAppColors.current
    Row(modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(label, color = c.text2, fontSize = 11.5.sp)
        Text(value, color = c.text, fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
    }
}

private fun fontLabel(scale: Float): String = when (scale) {
    0.9f -> "小"
    1.15f -> "大"
    else -> "标准"
}

@Composable
private fun TextInputDialog(
    title: String,
    placeholder: String,
    onDismiss: () -> Unit,
    onConfirm: (String) -> Unit,
) {
    val c = LocalAppColors.current
    var value by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title, color = c.text, fontSize = 16.sp, fontWeight = FontWeight.Bold) },
        text = {
            OutlinedTextField(
                value = value,
                onValueChange = { value = it },
                placeholder = { Text(placeholder, color = c.text3) },
                singleLine = true,
                colors = OutlinedTextFieldDefaults.colors(
                    focusedContainerColor = c.surface2, unfocusedContainerColor = c.surface2,
                    focusedTextColor = c.text, unfocusedTextColor = c.text,
                    focusedBorderColor = c.primary, unfocusedBorderColor = c.line2,
                ),
            )
        },
        confirmButton = {
            Button(onClick = { onConfirm(value) }, colors = ButtonDefaults.buttonColors(containerColor = c.primary)) {
                Text("确定")
            }
        },
        dismissButton = { OutlinedButton(onClick = onDismiss) { Text("取消") } },
    )
}

@Composable
private fun TermDialog(onDismiss: () -> Unit, onConfirm: (String, String, String) -> Unit) {
    val c = LocalAppColors.current
    var name by remember { mutableStateOf("") }
    var start by remember { mutableStateOf("2026-09-01") }
    var end by remember { mutableStateOf("2027-01-15") }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("新增学期", color = c.text, fontSize = 16.sp, fontWeight = FontWeight.Bold) },
        text = {
            Column {
                listOf(
                    Triple("学期名称", name, { v: String -> name = v }),
                    Triple("开始日期 YYYY-MM-DD", start, { v: String -> start = v }),
                    Triple("结束日期 YYYY-MM-DD", end, { v: String -> end = v }),
                ).forEach { (label, value, setter) ->
                    OutlinedTextField(
                        value = value,
                        onValueChange = setter,
                        label = { Text(label, fontSize = 11.sp) },
                        singleLine = true,
                        modifier = Modifier.padding(bottom = 8.dp),
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedContainerColor = c.surface2, unfocusedContainerColor = c.surface2,
                            focusedTextColor = c.text, unfocusedTextColor = c.text,
                            focusedBorderColor = c.primary, unfocusedBorderColor = c.line2,
                        ),
                    )
                }
            }
        },
        confirmButton = {
            Button(onClick = { onConfirm(name, start, end) }, colors = ButtonDefaults.buttonColors(containerColor = c.primary)) {
                Text("确定")
            }
        },
        dismissButton = { OutlinedButton(onClick = onDismiss) { Text("取消") } },
    )
}
