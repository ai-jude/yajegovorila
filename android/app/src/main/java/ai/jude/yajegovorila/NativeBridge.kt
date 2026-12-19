package ai.jude.yajegovorila

/**
 * Тонкий мост к нативной библиотеке `transcriber_jni` (см. `../jni/`).
 */
class NativeBridge {
    companion object {
        init {
            System.loadLibrary("transcriber_jni")
        }

        @JvmStatic
        external fun transcribe(modelsDir: String, audioPath: String): String?
    }
}
