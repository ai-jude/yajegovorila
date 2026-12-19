# Android-приложение «Яжеговорила»

Тонкая обвязка над нативной библиотекой `transcriber_jni` (см. `../jni/`).

## Сборка

1. Соберите `.so` под Android (нужны Rust + Android NDK):

   ```bash
   rustup target add aarch64-linux-android
   # соберите tinyasr для Android (см. ../scripts/build_tinyasr.ps1, но с --target aarch64-linux-android)
   # либо используйте CI-джобу android-arm64, которая делает это автоматически.
   ```

   Итог: `libtranscriber_jni.so` нужно положить в:

   ```
   app/src/main/jniLibs/arm64-v8a/libtranscriber_jni.so
   ```

2. Откройте папку `android/` в Android Studio и соберите APK
   (`Build → Build APK(s)`), либо из CLI:

   ```bash
   cd android
   ./gradlew assembleDebug
   ```

3. Установите `app/build/outputs/apk/debug/app-debug.apk` на устройство/эмулятор.

## Что делает

- Кнопка «Выбрать папку» — SAF (`ACTION_OPEN_DOCUMENT_TREE`), сохраняется постоянное
  разрешение на чтение/запись.
- Кнопка «Расшифровать» — запускает `TranscriptionWorker` (WorkManager), который
  рекурсивно обходит папку, для каждого аудиофайла копирует его во временный файл
  (нативный слой работает с путями ФС, а не `content://`), расшифровывает и пишет
  `.txt` в `filesDir/transcripts/`.

## Примечания

- Модели скачиваются по требованию в `filesDir/models` (нужен `INTERNET`).
- Скелет пишет результат во внутреннюю папку приложения; для записи в выбранную
  пользователем выходную папку (SAF) добавьте второй выбор дерева и `DocumentFile`.
- Нативный слой уже проверен: собирается под `aarch64-linux-android` в CI.
