#!/system/bin/sh
# TEST ONLY: simulate a module that hangs post-fs-data and bootloops the device.
# Disarm with: rm /data/adb/lambda_test_armed
if [ -f /data/adb/lambda_test_armed ]; then
  reboot
  # Keep blocking like a hung module would, until the reboot happens
  sleep 120
fi
