# Rust-only Android policy

**Java and Kotlin application code are forbidden in this repository.**

The Android application must remain a Rust cdylib launched through Android NativeActivity. Gameplay, rendering, UI/HUD, input, audio, resource loading, save data, and lifecycle integration belong in Rust crates.

Allowed platform components:
- Android SDK/NDK and their host-side build tools.
- The platform NativeActivity implementation supplied by Android.
- Rust crates that expose the NativeActivity entry point and use the NDK.

Forbidden project-owned application components:
- .java and .kt source files.
- Gradle build scripts/wrappers and Android Studio application modules.
- Java/Kotlin gameplay, UI, lifecycle, or JNI bridge layers.

The CI workflow rejects Java/Kotlin/Gradle application source files before building the ARM64 APK. This check is intentionally about project-owned application code; it does not prohibit the Android SDK's own host-side tools.

A successful APK build is only a packaging/compile milestone. It does not prove the 3D renderer, touch HUD, or playable vertical slice is complete.
