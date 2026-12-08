# Lambda bootloop test modules

**Test only — never install these on a device you care about.**

| Module | Behavior while `/data/adb/lambda_test_armed` exists |
|---|---|
| `lambda_test_bootloop_pfs` | reboots during `post-fs-data` |
| `lambda_test_bootloop_service` | reboots 5 s into `late_start service` |
| `lambda_test_benign` | nothing harmful (touches `/data/local/tmp/lambda_test_benign_ran`) |

Without the arm file, none of them does anything. To stop a loop by hand:
`adb shell su -c rm /data/adb/lambda_test_armed`.

`scripts/lambda_bootloop_test.sh` builds the zips into `out/lambda-test-modules/` and runs the
anti-bootloop scenarios against a running emulator that has Magisk Lambda installed.
