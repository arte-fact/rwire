### Changed: the sites deploy automatically from `main` (#79)

- The `sites` job of `.gitlab-ci.yml` is no longer manual: a push to `main` that changes a site deploys it. The gate, the rollback, `interruptible: false` and the `rwire-sites` resource group are unchanged.
- `deploy.sh` deploys only the tip of `main`: a pipeline that built an older commit logs `skip: …` and ends without deploying, so a late pipeline cannot put an older image back. If the tip cannot be read, it deploys and logs it.
- The site paths cover every example's `src/`, since the examples gallery embeds each example's `main.rs`.
- `deploy/README.md`: the newest green pipeline on `main` is the one to deploy by hand, and a host name's DNS record must point at the host before its Traefik router exists.
