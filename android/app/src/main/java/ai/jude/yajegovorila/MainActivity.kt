package ai.jude.yajegovorila

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.widget.Button
import android.widget.TextView
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.work.Data
import androidx.work.ExistingWorkPolicy
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import java.io.File

class MainActivity : AppCompatActivity() {

    private var folderUri: Uri? = null
    private lateinit var statusText: TextView
    private lateinit var resultsText: TextView

    private val pickFolder =
        registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
            if (uri != null) {
                // Если папка меняется, освобождаем прежнее постоянное разрешение.
                prefs().getString(PREF_FOLDER, null)?.let { old ->
                    if (old != uri.toString()) releaseFolderPermission(old)
                }
                try {
                    contentResolver.takePersistableUriPermission(
                        uri,
                        Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                    )
                } catch (e: SecurityException) {
                    Toast.makeText(this, "Не удалось закрепить доступ к папке", Toast.LENGTH_LONG).show()
                }
                folderUri = uri
                prefs().edit().putString(PREF_FOLDER, uri.toString()).commit()
                statusText.text = "Папка: ${uri.lastPathSegment}"
            }
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        statusText = findViewById(R.id.status_text)
        resultsText = findViewById(R.id.results_text)
        findViewById<Button>(R.id.pick_folder).setOnClickListener { pickFolder.launch(null) }
        findViewById<Button>(R.id.cancel_folder).setOnClickListener { cancelFolder() }
        findViewById<Button>(R.id.transcribe).setOnClickListener { start() }
        findViewById<Button>(R.id.open_transcripts).setOnClickListener { openTranscripts() }
        findViewById<Button>(R.id.refresh).setOnClickListener { refreshResults() }

        // Восстановить выбранную папку после перезапуска.
        prefs().getString(PREF_FOLDER, null)?.let { saved ->
            folderUri = Uri.parse(saved)
            statusText.text = "Папка: ${folderUri?.lastPathSegment}"
        }

        refreshResults()
    }

    override fun onResume() {
        super.onResume()
        refreshResults()
    }

    private fun start() {
        val uri = folderUri
        if (uri == null) {
            Toast.makeText(this, "Сначала выберите папку", Toast.LENGTH_SHORT).show()
            return
        }
        val modelsDir = File(filesDir, "models").absolutePath

        val data = Data.Builder()
            .putString(TranscriptionWorker.KEY_FOLDER, uri.toString())
            .putString(TranscriptionWorker.KEY_MODELS, modelsDir)
            .build()
        val request = OneTimeWorkRequestBuilder<TranscriptionWorker>()
            .setInputData(data)
            .build()
        WorkManager.getInstance(this).enqueueUniqueWork(
            TranscriptionWorker.UNIQUE_WORK_NAME,
            ExistingWorkPolicy.KEEP,
            request
        )

        statusText.text = "Расшифровка запущена…"
        resultsText.text = "Выполняется…"
    }

    private fun cancelFolder() {
        prefs().getString(PREF_FOLDER, null)?.let { releaseFolderPermission(it) }
        prefs().edit().remove(PREF_FOLDER).commit()
        folderUri = null
        statusText.text = getString(R.string.status_idle)
        Toast.makeText(this, "Выбор папки отменён", Toast.LENGTH_SHORT).show()
    }

    private fun releaseFolderPermission(saved: String) {
        try {
            contentResolver.releasePersistableUriPermission(
                Uri.parse(saved),
                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            )
        } catch (e: Exception) {
            // Разрешение уже могло быть освобождено — это не ошибка.
        }
    }

    private fun refreshResults() {
        val f = File(filesDir, "status.txt")
        if (f.exists()) {
            resultsText.text = f.readText()
        }
    }

    private fun openTranscripts() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && !hasTranscripts()) {
            Toast.makeText(this, "Пока нет расшифрованных записей", Toast.LENGTH_SHORT).show()
            return
        }

        val authority = "com.android.externalstorage.documents"
        val documentIds = listOf(
            "primary:${Environment.DIRECTORY_DOWNLOADS}/Yajegovorila",
            "primary:${Environment.DIRECTORY_DOWNLOADS}"
        )
        val mimeTypes = listOf(
            DocumentsContract.Document.MIME_TYPE_DIR,
            "resource/folder"
        )

        for (docId in documentIds) {
            val uri = DocumentsContract.buildDocumentUri(authority, docId)
            for (mime in mimeTypes) {
                val intent = Intent(Intent.ACTION_VIEW).apply {
                    setDataAndType(uri, mime)
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                }
                try {
                    startActivity(intent)
                    return
                } catch (e: ActivityNotFoundException) {
                    // Пробуем следующий вариант.
                } catch (e: Exception) {
                    // Пробуем следующий вариант.
                }
            }
        }

        Toast.makeText(
            this,
            "Не удалось открыть папку. Ищите её в «Загрузки/Yajegovorila»",
            Toast.LENGTH_LONG
        ).show()
    }

    private fun hasTranscripts(): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return true
        return try {
            val projection = arrayOf(MediaStore.Downloads._ID)
            val selection = "${MediaStore.Downloads.RELATIVE_PATH} LIKE ?"
            val args = arrayOf("${Environment.DIRECTORY_DOWNLOADS}/Yajegovorila%")
            contentResolver.query(
                MediaStore.Downloads.EXTERNAL_CONTENT_URI, projection, selection, args, null
            )?.use { cursor -> cursor.count > 0 } ?: false
        } catch (e: Exception) {
            true
        }
    }

    private fun prefs() = getSharedPreferences("app", Context.MODE_PRIVATE)

    companion object {
        private const val PREF_FOLDER = "folder_uri"
    }
}
