package ai.jude.yajegovorila

import android.content.ContentValues
import android.content.Context
import android.content.SharedPreferences
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import androidx.documentfile.provider.DocumentFile
import androidx.work.Worker
import androidx.work.WorkerParameters
import java.io.File

/**
 * Рекурсивно обходит выбранную папку (SAF), копирует каждый аудиофайл во
 * временный файл (нативный слой работает с путями ФС), расшифровывает и пишет
 * `.txt` в «Загрузки/Yajegovorila» (видно в Проводнике) + приватную копию.
 * Уже обработанные записи пропускаются (инкрементально).
 * Полный отчёт кладётся в filesDir/status.txt и показывается в UI.
 */
class TranscriptionWorker(context: Context, params: WorkerParameters) : Worker(context, params) {

    override fun doWork(): Result {
        val log = StringBuilder()
        val folder = inputData.getString(KEY_FOLDER)?.let(Uri::parse)
        val modelsDir = inputData.getString(KEY_MODELS)

        if (folder == null || modelsDir == null) {
            writeStatus("Ошибка: не задана папка или каталог моделей.")
            return Result.success()
        }

        val root = try {
            DocumentFile.fromTreeUri(applicationContext, folder)
        } catch (e: Exception) {
            null
        }
        if (root == null) {
            writeStatus("Ошибка: не удалось открыть папку. Выберите папку ещё раз.")
            return Result.success()
        }

        val audio = mutableListOf<DocumentFile>()
        try {
            collectAudio(root, audio)
        } catch (e: Exception) {
            writeStatus("Ошибка доступа к папке: ${e.message ?: "нет доступа"}. Выберите папку заново.")
            return Result.success()
        }

        val prefs = applicationContext.getSharedPreferences("app", Context.MODE_PRIVATE)
        val processed = HashSet(prefs.getStringSet(PREF_PROCESSED, emptySet()) ?: emptySet())
        val privateDir = File(applicationContext.filesDir, "transcripts").apply { mkdirs() }

        // Миграция: на первом запуске после обновления считаем уже готовыми те
        // записи, для которых расшифровка была сохранена прошлыми версиями.
        if (!prefs.getBoolean(PREF_MIGRATED, false)) {
            var changed = false
            for (f in audio) {
                val key = fingerprint(f)
                if (key in processed) continue
                val base = (f.name ?: continue).substringBeforeLast('.')
                if (File(privateDir, "$base.txt").exists()) {
                    processed.add(key)
                    changed = true
                }
            }
            if (changed) persistProcessed(prefs, processed)
            prefs.edit().putBoolean(PREF_MIGRATED, true).commit()
        }

        val newFiles = audio.filter { fingerprint(it) !in processed }
        log.appendLine("Найдено аудиофайлов: ${audio.size}")
        log.appendLine("Новых для расшифровки: ${newFiles.size} (уже обработано: ${audio.size - newFiles.size})")

        var done = 0
        var skipped = 0

        for (f in audio) {
            val name = f.name ?: continue
            val key = fingerprint(f)

            if (key in processed) {
                skipped++
                log.appendLine("[ПРОПУСК] $name — уже расшифрован")
                continue
            }

            val temp = File(applicationContext.cacheDir, name)
            try {
                val input = applicationContext.contentResolver.openInputStream(f.uri)
                if (input == null) {
                    log.appendLine("[SKIP] $name — не удалось прочитать файл")
                    continue
                }
                input.use { inputStream ->
                    temp.outputStream().use { out -> inputStream.copyTo(out) }
                }

                val text = NativeBridge.transcribe(modelsDir, temp.absolutePath) ?: ""
                if (text.isNotBlank()) {
                    saveTranscript(name, text)
                    processed.add(key)
                    persistProcessed(prefs, processed)
                    done++
                    log.appendLine("[OK] $name")
                    log.appendLine(text.take(400))
                    log.appendLine()
                } else {
                    log.appendLine("[SKIP] $name — пустой результат (нет голоса / не распознано)")
                }
            } catch (e: Throwable) {
                log.appendLine("[ERR] $name — ${e.message}")
            } finally {
                temp.delete()
            }
        }

        log.appendLine()
        log.appendLine("Готово: расшифровано новых $done, уже обработано $skipped, всего файлов ${audio.size}.")

        val modelFiles = File(modelsDir).listFiles()
        log.appendLine("Моделей в кэше: ${modelFiles?.size ?: 0}.")

        if (newFiles.isNotEmpty() && done == 0 && (modelFiles == null || modelFiles.isEmpty())) {
            log.appendLine()
            log.appendLine("Похоже, модели не скачались. Нужен интернет при первом запуске (~40 МБ).")
        } else if (done > 0) {
            log.appendLine("Тексты сохранены в «Загрузки/Yajegovorila».")
        }

        writeStatus(log.toString())
        return Result.success()
    }

    private fun fingerprint(f: DocumentFile): String =
        "${f.uri}|${f.name ?: ""}|${f.length()}|${f.lastModified()}"

    private fun persistProcessed(prefs: SharedPreferences, processed: Set<String>) {
        prefs.edit().putStringSet(PREF_PROCESSED, HashSet(processed)).commit()
    }

    private fun writeStatus(text: String) {
        File(applicationContext.filesDir, "status.txt").writeText(text)
    }

    private fun saveTranscript(name: String, text: String) {
        val base = name.substringBeforeLast('.')

        // Приватная копия (на всякий случай).
        val privateDir = File(applicationContext.filesDir, "transcripts").apply { mkdirs() }
        File(privateDir, "$base.txt").writeText(text)

        // Публичная копия в «Загрузки/Yajegovorila» (видна в Проводнике) на Android 10+.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val values = ContentValues().apply {
                put(MediaStore.Downloads.DISPLAY_NAME, "$base.txt")
                put(MediaStore.Downloads.MIME_TYPE, "text/plain")
                put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/Yajegovorila")
            }
            val uri = applicationContext.contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
            uri?.let {
                applicationContext.contentResolver.openOutputStream(it)?.use { os -> os.write(text.toByteArray()) }
            }
        }
    }

    private fun collectAudio(dir: DocumentFile, out: MutableList<DocumentFile>) {
        for (f in dir.listFiles()) {
            when {
                f.isDirectory -> collectAudio(f, out)
                f.isFile && isAudio(f.name) -> out.add(f)
            }
        }
    }

    private fun isAudio(name: String?): Boolean {
        val ext = name?.substringAfterLast('.', "")?.lowercase() ?: return false
        return ext in AUDIO_EXTS
    }

    companion object {
        const val KEY_FOLDER = "folder"
        const val KEY_MODELS = "models_dir"
        const val UNIQUE_WORK_NAME = "transcribe"
        private const val PREF_PROCESSED = "processed_files"
        private const val PREF_MIGRATED = "processed_migrated"
        private val AUDIO_EXTS = setOf("wav", "mp3", "m4a", "aac", "flac", "ogg", "oga", "opus")
    }
}
