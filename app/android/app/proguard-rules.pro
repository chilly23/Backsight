# Manifest components are kept by AAPT and the embedding by Flutter's own rules.
-keepattributes SourceFile,LineNumberTable
-renamesourcefileattribute SourceFile

# No diagnostics in system logs from release builds.
-assumenosideeffects class android.util.Log {
    public static int v(...);
    public static int d(...);
    public static int i(...);
}
