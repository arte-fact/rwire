### Changed: the sites deploy automatically from `main` (#79)

- The `sites` job of `.gitlab-ci.yml` is no longer manual: a push to `main` that changes a site deploys it. The gate, the rollback, `interruptible: false` and the `rwire-sites` resource group are unchanged.
- `deploy.sh` never puts an older image back: it stops when the running image is a newer commit of `main`, or when the tip of `main` is another commit that already has an image (the tip's pipeline deploys it). A docs-only tip builds no image, so the previous site change still deploys. If the tip cannot be read, it deploys and logs it.
- The site paths cover every example's `src/`, since the examples gallery embeds each example's `main.rs`.
- `deploy/README.md`: the newest green pipeline on `main` is the one to deploy by hand, and a host name's DNS record must point at the host before its Traefik router exists.
