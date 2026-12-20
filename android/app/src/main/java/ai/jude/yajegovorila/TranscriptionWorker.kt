package ai.jude.yajegovorila

import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.util.Log
import androidx.documentfile.provider.DocumentFile
import androidx.work.Worker
import androidx.work.WorkerParameters
import java.io.File

/**
 * Рекурсивно обходит выбранную папку (SAF), копирует каждый аудиофайл во
 * временный файл (нативный слой работает с путями ФС), расшифровывает и пишет
 * `.txt` в «Загрузки/Yajegovorila» (видно в Проводнике) + приватную копию.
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

        val root = DocumentFile.fromTreeUri(applicationContext, folder)
        if (root == null) {
            writeStatus("Ошибка: не удалось открыть папку. Выберите папку ещё раз.")
            return Result.success()
        }

        val audio = mutableListOf<DocumentFile>()
        collectAudio(root, audio)
        log.appendLine("Найдено аудиофайлов: ${audio.size}")

        var done = 0
        for (f in audio) {
            val name = f.name ?: continue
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
        log.appendLine("Готово: расшифровано $done из ${audio.size}.")

        val modelFiles = File(modelsDir).listFiles()
        log.appendLine("Моделей в кэше: ${modelFiles?.size ?: 0}.")

        if (audio.isNotEmpty() && done == 0 && (modelFiles == null || modelFiles.isEmpty())) {
            log.appendLine()
            log.appendLine("Похоже, модели не скачались. Нужен интернет при первом запуске (~40 МБ).")
        } else if (done > 0) {
            log.appendLine("Тексты сохранены в «Загрузки/Yajegovorila».")
        }

        writeStatus(log.toString())
        return Result.success()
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
        private const val TAG = "TranscriptionWorker"
        const val KEY_FOLDER = "folder"
        const val KEY_MODELS = "models_dir"
        private val AUDIO_EXTS = setOf("wav", "mp3", "m4a", "aac", "flac", "ogg", "oga", "opus")
    }
}
