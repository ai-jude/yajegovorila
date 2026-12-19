package ai.jude.yajegovorila

import android.content.Context
import android.net.Uri
import androidx.documentfile.provider.DocumentFile
import androidx.work.Worker
import androidx.work.WorkerParameters
import java.io.File

/**
 * Рекурсивно обходит выбранную папку (SAF), копирует каждый аудиофайл во
 * временный файл (нативный слой работает с путями ФС), расшифровывает и пишет
 * `.txt` в `filesDir/transcripts/`.
 */
class TranscriptionWorker(context: Context, params: WorkerParameters) : Worker(context, params) {

    override fun doWork(): Result {
        val folder = inputData.getString(KEY_FOLDER)?.let(Uri::parse) ?: return Result.failure()
        val modelsDir = inputData.getString(KEY_MODELS) ?: return Result.failure()

        val root = DocumentFile.fromTreeUri(applicationContext, folder) ?: return Result.failure()
        val audio = mutableListOf<DocumentFile>()
        collectAudio(root, audio)

        val outDir = File(applicationContext.filesDir, "transcripts").apply { mkdirs() }
        var done = 0

        for (f in audio) {
            val name = f.name ?: continue
            val temp = File(applicationContext.cacheDir, name)
            try {
                applicationContext.contentResolver.openInputStream(f.uri)?.use { input ->
                    temp.outputStream().use { input.copyTo(it) }
                } ?: continue

                val text = NativeBridge.transcribe(modelsDir, temp.absolutePath) ?: ""
                if (text.isNotBlank()) {
                    val base = name.substringBeforeLast('.')
                    File(outDir, "$base.txt").writeText(text)
                    done++
                }
            } finally {
                temp.delete()
            }
        }
        return Result.success()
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
        private val AUDIO_EXTS = setOf("wav", "mp3", "m4a", "aac", "flac", "ogg", "oga", "opus")
    }
}
