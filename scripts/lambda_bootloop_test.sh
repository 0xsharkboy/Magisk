#!/usr/bin/env bash
# Anti-bootloop scenarios for Magisk Lambda.
#
# Usage: scripts/lambda_bootloop_test.sh [A|B|C ...]   (default: A B C)
#
# Requirements: run from the repository root, a single emulator (or ANDROID_SERIAL) with
# Magisk Lambda installed and `adb shell su` granted. NEVER run this on a real device:
# the test modules intentionally bootloop the device.
#
# Environment: ADB (default: adb), BOOT_TIMEOUT in seconds (default: 900).

set -u

ADB=${ADB:-adb}
BOOT_TIMEOUT=${BOOT_TIMEOUT:-900}
SRC=scripts/lambda_test_modules
OUT=out/lambda-test-modules
DEV_TMP=/data/local/tmp
ARM=/data/adb/lambda_test_armed
MODS=/data/adb/modules
REPORTS=/data/adb/lambda/reports

# In safe mode (tier 2) su is not mounted in PATH: fall back to the magisk binary
SU_PICK='S=su; command -v su >/dev/null || S="/debug_ramdisk/magisk su";'
su_sh() { "$ADB" shell "$SU_PICK \$S -c '$*'" | tr -d '\r'; }
log() { echo "[lambda-test] $*"; }

# $1 = module dir name, $2 = versionCode
build_zip() {
  local name=$1 code=$2 work
  work=$(mktemp -d)
  cp -r "$SRC/$name/." "$work/"
  cp scripts/module_installer.sh "$work/META-INF/com/google/android/update-binary"
  sed -i "s/^versionCode=.*/versionCode=$code/; s/^version=.*/version=v$code/" "$work/module.prop"
  mkdir -p "$OUT"
  rm -f "$OUT/${name}_v$code.zip"
  (cd "$work" && zip -qr "$OLDPWD/$OUT/${name}_v$code.zip" .)
  rm -rf "$work"
  echo "$OUT/${name}_v$code.zip"
}

# $1 = module dir name, $2 = versionCode (default 1)
install_module() {
  local zip
  zip=$(build_zip "$1" "${2:-1}")
  "$ADB" push "$zip" "$DEV_TMP/lambda_test.zip" > /dev/null
  su_sh "magisk --install-module $DEV_TMP/lambda_test.zip" > /dev/null
  "$ADB" shell rm -f "$DEV_TMP/lambda_test.zip"
}

# Wait until the device has completed boot and stays up for 30 seconds of uptime.
wait_stable_boot() {
  local deadline=$((SECONDS + BOOT_TIMEOUT)) up
  sleep 10
  while [ $SECONDS -lt $deadline ]; do
    if [ "$("$ADB" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; then
      up=$("$ADB" shell cut -d. -f1 /proc/uptime 2>/dev/null | tr -d '\r')
      if [ -n "$up" ] && [ "$up" -ge 30 ]; then
        return 0
      fi
    fi
    sleep 5
  done
  return 1
}

reboot_and_wait() {
  "$ADB" reboot
  wait_stable_boot
}

cleanup() {
  # Re-enable modules the protection disabled during a previous scenario
  "$ADB" shell "$SU_PICK \$S -c sh" > /dev/null <<'EOS'
for m in /data/adb/modules/*; do
  [ -f "$m/lambda_protection" ] && rm -f "$m/disable" "$m/lambda_protection"
done
EOS
  su_sh "rm -f $ARM;rm -rf $MODS/lambda_test_* /data/adb/modules_update/lambda_test_* $REPORTS /data/adb/lambda/tier1_done; magisk --sqlite \"REPLACE INTO settings (key,value) VALUES(\\\"zygisk\\\",1)\"" > /dev/null
}

has() { [ "$(su_sh "[ -e $1 ] && echo y")" = y ]; }

latest_report_prop() {
  su_sh "d=\$(ls $REPORTS | sort | tail -n1); grep \"^$1=\" $REPORTS/\$d/summary.prop | cut -d= -f2-"
}

FAILS=0
check() { # description, command...
  local desc=$1; shift
  if "$@"; then log "  ok: $desc"; else log "  FAIL: $desc"; FAILS=$((FAILS + 1)); fi
}
prop_is() { [ "$(latest_report_prop "$1")" = "$2" ]; }
notified() { "$ADB" shell dumpsys notification --noredact 2>/dev/null | grep -q "lambda_bootloop"; }
protected() { has "$MODS/$1/disable" && has "$MODS/$1/lambda_protection"; }
enabled() { ! has "$MODS/$1/disable"; }

# Print the device state that explains a failure
dump_state() {
  log "  --- state dump ---"
  "$ADB" shell "$SU_PICK \$S -c sh" <<'EOS' 2>&1 | tr -d '\r' | sed 's/^/[lambda-test]     /'
echo "[modules]"; for m in /data/adb/modules/*; do echo "$m: $(ls "$m" | tr '\n' ' ')"; done
echo "[healthy]"; cat /data/adb/lambda/healthy_modules
echo "[tier1_done]"; ls /data/adb/lambda/tier1_done
echo "[reports]"; for r in /data/adb/lambda/reports/*; do echo "$r"; cat "$r/summary.prop"; echo "(trace)"; cat "$r/boot_trace"; done
echo "[trace.prev]"; cat /data/adb/lambda/boot_trace.prev
echo "[trace.cur]"; cat /data/adb/lambda/boot_trace
echo "[settings]"; magisk --sqlite "SELECT * FROM settings"
echo "[log]"; grep -hiE "lambda|safe mode|protection|exec \[|boot-complete|post-fs-data mode" /cache/magisk.log.bak /cache/magisk.log
EOS
}

# $1 = number of failed checks before the scenario started
scenario_end() {
  [ $FAILS -gt "$1" ] && dump_state
  cleanup
  # Leave a normal boot (not safe mode) for the next scenario
  reboot_and_wait || log "  WARNING: device did not come back after cleanup"
}

scenario_A() {
  log "Scenario A: new toxic module + updated benign module -> tier 1, only suspects disabled"
  local start=$FAILS
  cleanup
  install_module benign 1
  reboot_and_wait || { log "  FAIL: initial boot"; FAILS=$((FAILS + 1)); return; }
  install_module bootloop_pfs 1
  install_module benign 2
  su_sh "touch $ARM"
  if ! reboot_and_wait; then log "  FAIL: device never stabilized"; FAILS=$((FAILS + 1)); scenario_end $start; return; fi
  check "bootloop_pfs disabled by protection" protected lambda_test_bootloop_pfs
  check "benign (updated) disabled by protection" protected lambda_test_benign
  check "report tier=1" prop_is tier 1
  check "report culprit=lambda_test_bootloop_pfs" prop_is culprit lambda_test_bootloop_pfs
  check "app notified (bootloop notification posted)" notified
  if [ -n "${SCREENSHOT_DIR:-}" ]; then
    "$ADB" shell am start -n io.github.magisklambda/com.topjohnwu.magisk.ui.MainActivity --es section bootloop > /dev/null
    sleep 10
    "$ADB" exec-out screencap -p > "$SCREENSHOT_DIR/bootloop_reports.png"
  fi
  scenario_end $start
}

scenario_B() {
  log "Scenario B: toxic module already healthy, named by the trace -> tier 1, only it disabled"
  local start=$FAILS
  cleanup
  install_module bootloop_pfs 1
  install_module benign 1
  reboot_and_wait || { log "  FAIL: initial boot"; FAILS=$((FAILS + 1)); return; }
  su_sh "touch $ARM"
  if ! reboot_and_wait; then log "  FAIL: device never stabilized"; FAILS=$((FAILS + 1)); scenario_end $start; return; fi
  check "bootloop_pfs disabled by protection" protected lambda_test_bootloop_pfs
  check "benign (healthy, innocent) still enabled" enabled lambda_test_benign
  check "report tier=1" prop_is tier 1
  check "report culprit=lambda_test_bootloop_pfs" prop_is culprit lambda_test_bootloop_pfs
  check "report zygisk_disabled=0" prop_is zygisk_disabled 0
  scenario_end $start
}

scenario_D() {
  log "Scenario D: healthy module looping in service (no suspect, no culprit) -> tier 2"
  local start=$FAILS
  cleanup
  install_module bootloop_service 1
  reboot_and_wait || { log "  FAIL: initial boot"; FAILS=$((FAILS + 1)); return; }
  su_sh "touch $ARM"
  if ! reboot_and_wait; then log "  FAIL: device never stabilized"; FAILS=$((FAILS + 1)); scenario_end $start; return; fi
  check "bootloop_service disabled by protection" protected lambda_test_bootloop_service
  check "report tier=2" prop_is tier 2
  check "report zygisk_disabled=1" prop_is zygisk_disabled 1
  scenario_end $start
}

scenario_C() {
  log "Scenario C: two toxic modules installed together -> tier 1, both disabled"
  local start=$FAILS
  cleanup
  install_module bootloop_pfs 1
  install_module bootloop_service 1
  su_sh "touch $ARM"
  if ! reboot_and_wait; then log "  FAIL: device never stabilized"; FAILS=$((FAILS + 1)); scenario_end $start; return; fi
  check "bootloop_pfs disabled by protection" protected lambda_test_bootloop_pfs
  check "bootloop_service disabled by protection" protected lambda_test_bootloop_service
  check "report tier=1" prop_is tier 1
  check "report culprit=lambda_test_bootloop_pfs" prop_is culprit lambda_test_bootloop_pfs
  scenario_end $start
}

if [ "$(su_sh id | grep -c 'uid=0')" != 1 ]; then
  echo "adb shell su is not available" >&2
  exit 2
fi

for s in "${@:-A B C D}"; do
  for one in $s; do
    "scenario_$one"
  done
done

if [ $FAILS -eq 0 ]; then log "PASS"; else log "FAIL ($FAILS checks)"; fi
[ $FAILS -eq 0 ]
