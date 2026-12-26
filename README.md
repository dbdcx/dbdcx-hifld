<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="logo/banner-dark-theme.svg">
    <img src="logo/banner-light-theme.svg" alt="dbdcx" width="180">
  </picture>
</p>
<p align="center"><strong>HIFLD: U.S. Infrastructure</strong></p>

---

A [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension. Hospitals, fire and EMS stations, transmission lines,
electric utilities, cellular towers and antennas in the United States, from the archived snapshot of HIFLD Open of
August 2025. [More](docs/hifld.md).

```sql
SELECT * FROM hifld_transmission_lines(bbox => ARRAY[-90.4, 32.2, -90.0, 32.5]) LIMIT 10
```

```sh
bazel build //:hifld   # bazel-bin/hifld.wasm
bazel test //...
```

`dbdcx.yaml` declares the extension. A tag `v<version>` publishes a signed release, with the workflow of the SDK.
