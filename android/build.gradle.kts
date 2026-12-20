plugins {
    id("com.android.application") version "9.5.3" apply false
}

// AGP 9's built-in Kotlin does not register `prepareKotlinBuildScriptModel`,
// but Android Studio invokes it during Gradle sync. Register a no-op stub.
subprojects {
    tasks.register("prepareKotlinBuildScriptModel")
}
