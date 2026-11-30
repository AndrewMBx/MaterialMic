# Material Mic ProGuard / R8 rules.
# The default Android rules plus the libraries' own consumer rules are enough for now.

# Google's QR scanner module is looked up by name inside Google Play services' client library.
-keep class com.google.mlkit.vision.codescanner.** { *; }
-keep class com.google.mlkit.vision.barcode.common.** { *; }
-dontwarn com.google.mlkit.**
