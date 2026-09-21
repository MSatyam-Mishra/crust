# The Crust activity

`CrustActivity.java` is the Android activity Crust apps run in: a
`NativeActivity` (Crust draws the UI itself) that can also open the system
photo picker, document picker, folder picker and camera, and hand the results
back to Rust.

`classes.dex` is the compiled version, shipped inside the `crust` CLI and added
to every APK and App Bundle whose manifest names `dev.crust.CrustActivity`, so
building an app never needs a JDK.

Rebuild it after changing the Java (from this directory):

```sh
SDK="$LOCALAPPDATA/Android/Sdk"            # or $ANDROID_HOME
JAR="$SDK/platforms/android-34/android.jar"
javac -source 8 -target 8 -bootclasspath "$JAR" -classpath "$JAR" -d build CrustActivity.java
"$SDK/build-tools/35.0.0/d8" --release --min-api 26 --lib "$JAR" --output . build/dev/crust/*.class
rm -rf build
```
