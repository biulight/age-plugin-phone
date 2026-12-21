"""Run the Android confirmation callbacks on the JVM without an Android runtime."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
SOURCE = (HERE.parents[1] / "plugins/tauri-plugin-phone-identity/android/src/main/java"
          / "io/github/biulight/phone_identity")


def section(source, start, end):
    if source.count(start) != 1:
        raise ValueError(f"Expected one source marker: {start}")
    pos = source.index(start)
    return source[pos:source.index(end, pos)]


def assemble():
    plugin = (SOURCE / "PhoneIdentityPlugin.kt").read_text()
    language = (SOURCE / "PresentationLanguage.kt").read_text()
    # Compile the original method bodies, including the target recheck and
    # dialog ownership guards. Fail if the background hook is disconnected.
    stop = section(plugin, "    override fun onStop()", "    override fun onDestroy(")
    if "cancelLifecycle()" not in stop or "wifiForeground = false" not in stop:
        raise ValueError("Check the lifecycle stop hook")
    methods = section(plugin, "    fun revokePairing(", "    @Command\n    fun scanPairingOffer(")
    methods += section(plugin, "    private fun startLifecycleConfirmation(", "    private fun identityStatusReport(")
    methods += section(plugin, "    private class PendingLifecycle(", "    companion object {")
    prompts = section(language, "internal enum class PresentationLanguage", "internal fun Context.languagePreference")
    template = (HERE / "LifecycleFixture.kt").read_text()
    return template.replace("// PRODUCTION_PROMPTS", prompts).replace("// PRODUCTION_CALLBACKS", methods)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gradle-home", type=Path, help="use the Kotlin compiler bundled with Gradle 8.14.3")
    home = parser.parse_args().gradle_home
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp) / "LifecycleFixture.kt"
        source.write_text(assemble())
        jar = Path(tmp) / "fixture.jar"
        if home:
            lib = home.resolve() / "lib"
            stdlib, = lib.glob("kotlin-stdlib-[0-9]*.jar")
            compiler = ["java", "-cp", str(lib / "*"), "org.jetbrains.kotlin.cli.jvm.K2JVMCompiler",
                        "-no-reflect", "-no-stdlib", "-cp", str(stdlib)]
            runtime = os.pathsep.join([str(jar), str(stdlib)])
        else:
            compiler = ["kotlinc", "-include-runtime"]
            runtime = str(jar)
        subprocess.run([*compiler, str(source), "-d", str(jar)], check=True)
        subprocess.run(["java", "-cp", runtime, "LifecycleFixtureKt"], check=True)


if __name__ == "__main__":
    main()
