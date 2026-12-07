# Switching between official Magisk and Magisk Lambda

Official Magisk and Magisk Lambda use different app package names
(`com.topjohnwu.magisk` and `io.github.magisklambda`) and different signing keys. Each Magisk core
only recognizes the app signed with its own key as its manager, so installing the other app is
not enough: you also need to install the matching Magisk core.

Both share `/data/adb`, so your modules and common settings (root grants, DenyList, Zygisk) are
kept in both directions.

## From official Magisk to Magisk Lambda

### Direct install (no computer needed)

1. Install the Magisk Lambda APK. It can stay installed next to the official app.
2. Grant root to Magisk Lambda: open it and accept the root request, or grant it from the
   *Superuser* tab of the official app.
3. In Magisk Lambda, tap *Update* → *Direct install* → *Let's go*, then reboot.
4. If Magisk Lambda asks for *additional setup* after the reboot, accept it; it reboots once more.
5. Uninstall the official Magisk app.

### Patch and flash

Use this if Direct install is not available (e.g. Magisk is not currently installed).

1. Install the Magisk Lambda APK.
2. In Magisk Lambda, patch your stock boot (or init_boot) image.
3. Flash the patched image (e.g. with `fastboot`, or Odin on Samsung devices) and reboot.
4. Uninstall the official Magisk app.

## From Magisk Lambda back to official Magisk

The same two methods work in reverse: install the official Magisk APK, grant it root from Magisk
Lambda, then use *Direct install* in the official app (or patch and flash with it). Uninstall
Magisk Lambda afterwards.

Lambda-only data (planned: SuList, Lambda settings, bootloop reports, module backups) will be
stored separately, so official Magisk ignores it and Lambda can reuse it if you come back.
