plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val syncWebAssets by tasks.registering(Sync::class) {
    from(rootProject.file("../web")) {
        include("index.html", "favicon.png", "fonts/**")
    }
    into(layout.buildDirectory.dir("generated/webAssets/web"))
}

android {
    namespace = "com.campusweekly.news"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.campusweekly.news"
        minSdk = 26
        targetSdk = 35
        versionCode = 113
        versionName = "1.1.3"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName("debug")
        }
        debug {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }

    sourceSets {
        getByName("main") {
            assets.srcDir(layout.buildDirectory.dir("generated/webAssets"))
        }
    }
}

tasks.named("preBuild") {
    dependsOn(syncWebAssets)
}

dependencies {
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.appcompat:appcompat:1.7.0")
}
