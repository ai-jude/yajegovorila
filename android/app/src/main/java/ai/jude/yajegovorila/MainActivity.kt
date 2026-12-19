package ai.jude.yajegovorila

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.widget.Button
import android.widget.TextView
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.work.Data
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import java.io.File

class MainActivity : AppCompatActivity() {

    private var folderUri: Uri? = null
    private lateinit var statusText: TextView

    private val pickFolder =
        registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
            if (uri != null) {
                contentResolver.takePersistableUriPermission(
                    uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                )
                folderUri = uri
                statusText.text = "Папка: ${uri.lastPathSegment}"
            }
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        statusText = findViewById(R.id.status_text)
        findViewById<Button>(R.id.pick_folder).setOnClickListener { pickFolder.launch(null) }
        findViewById<Button>(R.id.transcribe).setOnClickListener { start() }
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
        WorkManager.getInstance(this).enqueue(request)

        statusText.text = "Расшифровка запущена…"
    }
}
