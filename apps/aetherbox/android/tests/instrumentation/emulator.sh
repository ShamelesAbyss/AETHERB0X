# Shared emulator assertion. No personal device fallback or default target.
serial="${ANDROID_SERIAL:?set ANDROID_SERIAL to a disposable emulator}"
[[ "$serial" =~ ^emulator-[0-9]+$ ]] || { echo "Refusing non-emulator serial" >&2; exit 1; }
on_avd() { adb -s "$serial" "$@"; }
qemu="$(on_avd shell getprop ro.kernel.qemu | tr -d '\r')"
[[ "$qemu" == 1 ]] || { echo "Emulator identity not confirmed" >&2; exit 1; }
package=com.shamelessabyss.aetherbox
