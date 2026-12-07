# Releasing Magisk Lambda

## Versioning

Lambda versions follow the upstream Magisk version they are based on, plus a Lambda revision.

| | Format | Example |
|---|---|---|
| Version name | `<upstream version>-lambda.<revision>` | `31.1-lambda.1` |
| Git tag | `v<version name>` | `v31.1-lambda.1` |
| versionCode | `<upstream versionCode> + <revision>` | `31100 + 1 = 31101` |

- The revision is between 1 and 99 and restarts at 1 for every new upstream base.
- Upstream versionCodes are multiples of 100, so Lambda versionCodes always sort between two
  upstream releases and the app's `atLeast_*` checks keep working.
- The in-app updater only accepts tags in this format (see `parseReleaseVersionCode` in
  `app/core/src/main/java/com/topjohnwu/magisk/core/model/UpdateInfo.kt`). Releases with any other
  tag are ignored.

## Signing

The daemon only accepts a manager APK signed with the certificate embedded at build time
(`TRUSTED_CERT`). **Keep the release keystore safe: losing it means existing users can no longer
update in place.**

Create `config.prop` at the repository root (never commit it):

```properties
version=31.1-lambda.1
keyStore=path/to/release.jks
keyStorePass=...
keyAlias=...
keyPass=...
```

## Steps

1. Set `magisk.versionCode` in `app/gradle.properties` to the new versionCode (e.g. `31101`).
2. Set `version` in `config.prop` to the new version name.
3. Build: `./build.py -r all` (release) and `./build.py all` (debug).
4. Create a GitHub release on `0xsharkboy/magisk` with tag `v<version name>`. Attach:
   - `out/app-release.apk` (the updater picks the asset whose name ends with `.apk` and does not
     contain `debug`);
   - `out/app-debug.apk` (used by the Debug update channel; the name must be exactly
     `app-debug.apk`).
5. Mark the release as a pre-release to publish it only on the Beta channel. A normal release
   reaches both Stable and Beta.
