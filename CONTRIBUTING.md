# Contributing to OrangeOS

Thank you for your interest in contributing to OrangeOS!

## Licensing & Developer Certificate of Origin

All contributions to OrangeOS are licensed under **`GPL-3.0-only`** (see
[LICENSE](LICENSE)). By submitting a pull request, you agree that your
contributions will be licensed under `GPL-3.0-only` and that you have the right
to submit them.

Every commit **must** include a `Signed-off-by` line (Developer Certificate of
Origin):

```sh
git commit -s -m "Describe your change"
```

Example:
```text
Signed-off-by: Your Name <your.email@example.com>
```

## Building & Testing Locally

1. **Format check:**
   ```sh
   cargo fmt --check
   ```
2. **Run workspace tests:**
   ```sh
   cargo test --workspace
   ```
3. **Build release binaries:**
   ```sh
   cargo build --workspace --release
   ```
4. **Build Alpine ISO & WSL2 rootfs (Linux / Docker):**
   ```sh
   sudo bash build/build-alpine-image.sh
   ```

## Pull Request Rules

- Keep changes focused and incremental; avoid unrelated refactoring.
- Ensure `cargo fmt --check` and `cargo test --workspace` pass with zero errors.
- Do not commit `target/`, `dist/`, `qa/`, `*.iso`, `*.tar.gz`, `*.opa`, secrets,
  or personal data.
- Describe what changed, why it is needed, and how it was tested.
- All participants must follow [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
