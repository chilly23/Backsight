# Manifest components are kept by AAPT, and names of native methods by the default rules.
-keepattributes SourceFile,LineNumberTable
-renamesourcefileattribute SourceFile

# No diagnostics in system logs from release builds.
-assumenosideeffects class android.util.Log {
    public static int v(...);
    public static int d(...);
    public static int i(...);
}
