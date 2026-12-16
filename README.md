# transcriber-core

Локальная расшифровка записей разговоров на базе [tinyasr](https://github.com/dkaraush/tinyasr)
(ASR + tinylid для языка + Silero VAD). Этап 1 — Windows-ядро: сканирование папки,
декодирование, детекция голоса, определение языка, расшифровка в `.txt`.

Полный план: [`../transcription-app-plan.md`](../transcription-app-plan.md).

## Требования для сборки

- Rust (stable), MSVC toolchain (Windows) или соответствующий линкер.
- git и сеть (для сборки tinyasr и загрузки зависимостей/моделей).

## Сборка (локально)

```powershell
# 1. Собрать tinyasr и положить статическую библиотеку в ./native
./scripts/build_tinyasr.ps1

# 2. Скачать модели в ./models_cache (по требованию; базовые ru/en/uk предустановлены)
./scripts/fetch_models.ps1

# 3. Юнит-тесты чистой логики (без tinyasr)
cargo test

# 4. Полные тесты + сборка с FFI
cargo test --features native
cargo build --release --features native
```

## Запуск (CLI)

```powershell
.\target\release\transcriber.exe --in D:\записи --out D:\расшифровки --models-dir .\models_cache
```

## Структура

```
native/include/        вендоренные заголовки C API (tinyasr.h, tinylid.h)
models/manifest.json   «код языка → файл модели»
scripts/               build_tinyasr.ps1, fetch_models.ps1, check_ffi.py, gen_testdata.py
testdata/              фикстуры: sample_16k_mono.wav (декод), golden/*.wav + *.expected.txt (расшифровка)
src/text.rs            сборка текста из слов (join) — чистая логика
src/models.rs          манифест и маршрутизация языка — чистая логика
src/audio.rs           декодирование + ресемплинг в 16 кГц mono float
src/detect.rs          VAD (есть ли голос) + tinylid (язык) [native]
src/asr.rs             расшифровка файла через tinyasr_file_* [native]
src/state.rs           SQLite-индекс обработанных файлов
src/orchestrator.rs    конвейер «скан → декод → VAD → LID → ASR → .txt» [native]
```

## Лицензия

GPL-3.0-or-later (наследуется от tinyasr и его моделей). Приложение обязано
публиковать исходный код.
