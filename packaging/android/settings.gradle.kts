// OctaveCraft for Android: a NativeActivity APK around the Rust app
// (apps/octavecraft). package.sh builds the Rust library with cargo-ndk into
// app/src/main/jniLibs first; Gradle only packages and signs.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "octavecraft-android"
include(":app")
