# Publishing idleddc

## GitHub

1. Update the version in Cargo.toml, run `cargo check` to refresh Cargo.lock
   and commit both files. Review the dependencies and license in the
   [Arch recipe](packaging/aur/PKGBUILD.in). Reset `pkgrel` to 1 for a new
   upstream version.
2. Push the commit to main and wait for CI. The Arch job runs makepkg as
   an unprivileged user and tests the source archive. To reproduce it on a
   clean x86-64 Arch system, install base-devel, git, rust and just, then run
   `packaging/aur/build.sh` from a clean checkout.
3. Tag the tested commit with an annotated `vX.Y.Z` tag and push that tag.
   The workflow checks the version against Cargo.toml, runs CI again and
   publishes a GitHub Release with the tested source archive, x86-64 Arch
   package, checksums and `aur.tar.gz`. Never move a published tag or replace
   its source archive.

## Arch User Repository

The [AUR submission guidelines](https://wiki.archlinux.org/title/AUR_submission_guidelines)
require an AUR account and registered SSH key. Keep that key on your own
machine. GitHub Actions prepares the files, and the maintainer reviews and
publishes them to AUR. A GitHub release alone cannot update AUR metadata.

For the first submission, clone the empty repository with
`git clone ssh://aur@aur.archlinux.org/cosmic-ext-idleddc.git`.
Use the same checkout for subsequent updates. From that clean checkout,
substitute the tag being published below.

```sh
git pull --ff-only  # skip on the first submission
tag=v0.1.0
assets=$(mktemp -d)
gh release download "$tag" --repo kiroushi/idleddc --dir "$assets" \
  --pattern aur.tar.gz --pattern SHA256SUMS
(cd "$assets" && sha256sum --check --ignore-missing SHA256SUMS)
tar -xf "$assets/aur.tar.gz" PKGBUILD .SRCINFO
git add PKGBUILD .SRCINFO
git diff --cached
```

Review the maintainer contact, dependencies, version, source URL and SHA-256.
Build from the published source as an unprivileged user in a clean Arch
environment. When the following checks pass, commit and push to AUR.

```sh
makepkg --cleanbuild --clean --syncdeps
makepkg --printsrcinfo | diff -u .SRCINFO -
git commit -m "Update cosmic-ext-idleddc to $tag"
git push -u origin HEAD:master
```

Confirm the version on the [package page](https://aur.archlinux.org/packages/cosmic-ext-idleddc).
Shelly and other AUR helpers can now discover the update. For a packaging fix
to an existing version, increment `pkgrel` in the AUR checkout and regenerate
`.SRCINFO` with `makepkg --printsrcinfo > .SRCINFO`. Leave the original release
assets unchanged.
