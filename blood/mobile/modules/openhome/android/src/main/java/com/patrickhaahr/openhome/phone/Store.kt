package com.patrickhaahr.openhome.phone

import android.content.Context
import android.database.Cursor
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import androidx.core.content.contentValuesOf
import androidx.core.database.sqlite.transaction
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

private const val FILE = "openhome.db"
private const val VERSION = 1

internal class Store(context: Context) {
    private val inOrder = Dispatchers.IO.limitedParallelism(1)
    private val cipher = ApiKeyCipher()
    private val database by lazy { Database(context).writableDatabase }

    suspend fun read(): String =
        withContext(inOrder) {
            buildString {
                database.rawQuery("SELECT install, sealed_api_key IS NOT NULL FROM phone", null).use {
                    it.moveToFirst()
                    append("""{"install":"${it.getString(0)}","has_key":${it.getInt(1) == 1},"records":{""")
                }
                database.rawQuery("SELECT kind, body FROM record ORDER BY kind, id", null).use { appendByKind(it) }
                append("}}")
            }
        }

    suspend fun write(batch: String): Reply =
        withContext(inOrder) {
            val changes = JSONObject(batch)
            val sealed = changes.text("api_key")?.let { cipher.seal(it) ?: return@withContext Reply.Refusal.NO_KEY }
            database.transaction(exclusive = false) {
                for (record in changes.objects("put")) {
                    execSQL(
                        "INSERT OR REPLACE INTO record (kind, id, body) VALUES (?, ?, ?)",
                        arrayOf(record.getString("kind"), record.getLong("id"), record.getString("body")),
                    )
                }
                for (record in changes.objects("drop")) {
                    execSQL(
                        "DELETE FROM record WHERE kind = ? AND id = ?",
                        arrayOf(record.getString("kind"), record.getLong("id")),
                    )
                }
                if (sealed != null) {
                    update("phone", contentValuesOf("sealed_api_key" to sealed.ciphertext, "api_key_iv" to sealed.iv), null, null)
                }
            }
            Reply.Answer("")
        }

    suspend fun apiKey(): String? =
        withContext(inOrder) {
            database.rawQuery("SELECT sealed_api_key, api_key_iv FROM phone WHERE sealed_api_key IS NOT NULL", null).use {
                if (it.moveToFirst()) cipher.open(SealedApiKey(it.getBlob(0), it.getBlob(1))) else null
            }
        }
}

private class Database(context: Context) : SQLiteOpenHelper(context, FILE, null, VERSION) {
    init {
        setWriteAheadLoggingEnabled(true)
    }

    override fun onConfigure(db: SQLiteDatabase) = db.execSQL("PRAGMA synchronous = FULL")

    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL("CREATE TABLE record (kind TEXT NOT NULL, id INTEGER NOT NULL, body TEXT NOT NULL, PRIMARY KEY (kind, id))")
        db.execSQL("CREATE TABLE phone (install TEXT NOT NULL, sealed_api_key BLOB, api_key_iv BLOB)")
        db.execSQL("INSERT INTO phone (install) VALUES (?)", arrayOf(UUID.randomUUID().toString()))
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) =
        error("No version before $VERSION was ever installed")
}

private fun StringBuilder.appendByKind(rows: Cursor) {
    var open: String? = null
    while (rows.moveToNext()) {
        val kind = rows.getString(0)
        if (kind == open) {
            append(',')
        } else {
            if (open != null) append("],")
            append(JSONObject.quote(kind)).append(":[")
            open = kind
        }
        append(rows.getString(1))
    }
    if (open != null) append(']')
}

private fun JSONObject.objects(name: String): Sequence<JSONObject> {
    val list = optJSONArray(name) ?: JSONArray()
    return (0..<list.length()).asSequence().map(list::getJSONObject)
}

internal fun JSONObject.text(name: String): String? = if (isNull(name)) null else getString(name)
