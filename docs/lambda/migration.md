# Switching between official Magisk and Magisk Lambda

Official Magisk and Magisk Lambda use different app package names
(`com.topjohnwu.magisk` and `io.github.magisklambda`) and different signing keys. Each Magisk core
only recognizes the app signed with its own key as its manager. Installing the other app is
therefore not enough: you also need to install the matching Magisk core, by patching your boot
image with the new app and flashing it.

Both share `/data/adb`, so your modules and common settings (root grants, DenyList, Zygisk) are
kept in both directions.

## From official Magisk to Magisk Lambda

1. Install the Magisk Lambda APK.
2. In Magisk Lambda, patch your stock boot (or init_boot) image.
3. Flash the patched image (e.g. with `fastboot`) and reboot.
4. Uninstall the official Magisk app.

## From Magisk Lambda back to official Magisk

1. Install the official Magisk APK.
2. In official Magisk, patch your stock boot (or init_boot) image.
3. Flash the patched image and reboot.
4. Uninstall Magisk Lambda.

Lambda-only data (planned: SuList, Lambda settings, bootloop reports, module backups) will be
stored separately, so official Magisk ignores it and Lambda can reuse it if you come back.
