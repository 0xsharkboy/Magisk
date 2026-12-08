#!/system/bin/sh
# TEST ONLY: simulate a module that bootloops the device during late_start service.
# Disarm with: rm /data/adb/lambda_test_armed
if [ -f /data/adb/lambda_test_armed ]; then
  sleep 5
  reboot
fi
