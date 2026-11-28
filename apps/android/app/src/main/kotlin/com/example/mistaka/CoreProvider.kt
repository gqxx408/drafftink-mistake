package com.example.mistaka

import android.content.Context
import uniffi.mistaka_ffi.MistakaCore

/** 单例：SQLite 连接与迁移只做一次，绝不每条列表项 open()。 */
object CoreProvider {
    @Volatile
    private var instance: MistakaCore? = null

    fun get(ctx: Context): MistakaCore = instance ?: synchronized(this) {
        instance ?: run {
            val dir = java.io.File(ctx.filesDir, "mistaka").apply { mkdirs() }
            MistakaCore.open(
                java.io.File(dir, "mistaka.db").absolutePath,
                dir.absolutePath,
            ).also { instance = it }
        }
    }
}
