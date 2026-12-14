import java.security.KeyStore
import java.util.Properties

plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

// The release key comes from the environment (CI: ANDROID_KEYSTORE_FILE, ANDROID_KEYSTORE_PASSWORD,
// ANDROID_KEY_ALIAS, ANDROID_KEY_PASSWORD, from its secrets) or else from android/key.properties
// (storeFile, storePassword, keyAlias, keyPassword), which is never committed. The environment takes
// the values as they are, so a password with $, \ or # needs no escaping; a line break at the end (a
// secret set from a file or with echo) is dropped. Without either the build is signed with the debug
// key, good enough to try the app on a phone but not to publish it.
val keyProperties = Properties().apply {
    val file = rootProject.file("key.properties")
    if (file.exists()) file.inputStream().use { load(it) }
    mapOf(
        "storeFile" to "ANDROID_KEYSTORE_FILE",
        "storePassword" to "ANDROID_KEYSTORE_PASSWORD",
        "keyAlias" to "ANDROID_KEY_ALIAS",
        "keyPassword" to "ANDROID_KEY_PASSWORD",
    ).forEach { (key, env) ->
        System.getenv(env)?.trimEnd('\n', '\r')?.takeIf { it.isNotEmpty() }?.let { setProperty(key, it) }
    }
    // A PKCS12 keystore (the default of keytool) has one password for the store and its key. The signer of
    // Gradle still takes keyPassword as it is, so a key password that differs from the store password fails
    // late with "Given final block not properly padded" (keytool itself ignores -keypass for PKCS12 and does
    // not notice). For PKCS12 the store password is therefore used for the key too.
    val storeFile = getProperty("storeFile")
    val storePassword = getProperty("storePassword")
    if (storeFile != null && storePassword != null) {
        val opensAsPkcs12 = runCatching<Unit> {
            val store = KeyStore.getInstance("PKCS12")
            rootProject.file(storeFile).inputStream().use { input -> store.load(input, storePassword.toCharArray()) }
        }.isSuccess
        if (opensAsPkcs12) {
            if (getProperty("keyPassword").let { it != null && it != storePassword }) {
                logger.warn("The key password differs from the keystore password; a PKCS12 keystore has only one, so the keystore password is used.")
            }
            setProperty("keyPassword", storePassword)
        }
    }
}

android {
    namespace = "com.the_abraham_box.psalm"
    compileSdk = flutter.compileSdkVersion

    compileOptions {
        // flutter_local_notifications (the notifications of new media and of the CD inbox) needs the newer Java library on old Android.
        isCoreLibraryDesugaringEnabled = true
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        // TODO: Specify your own unique Application ID (https://developer.android.com/studio/build/application-id.html).
        applicationId = "com.the_abraham_box.psalm"
        // You can update the following values to match your application needs.
        // For more information, see: https://flutter.dev/to/review-gradle-config.
        minSdk = flutter.minSdkVersion
        targetSdk = flutter.targetSdkVersion
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        // You can force using the value of versionCode by specifying the `-P force-version-code-ignoring-abi=true`
        // flag during build.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    signingConfigs {
        create("release") {
            if (keyProperties.containsKey("storeFile")) {
                storeFile = rootProject.file(keyProperties.getProperty("storeFile"))
                storePassword = keyProperties.getProperty("storePassword")
                keyAlias = keyProperties.getProperty("keyAlias")
                keyPassword = keyProperties.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            signingConfig = if (keyProperties.containsKey("storeFile")) {
                signingConfigs.getByName("release")
            } else {
                signingConfigs.getByName("debug")
            }
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}

dependencies {
    coreLibraryDesugaring("com.android.tools:desugar_jdk_libs:2.1.4")
}
