# Deploying the rwire sites

The four sites (website, docs, design system, examples) run from one image,
`rwire-sites:<commit sha>`, behind the host's Traefik. The plan is
arte-fact/rwire#47.

## How a push to `main` deploys

A read-only pull mirror of this repository on our GitLab runs `.gitlab-ci.yml`:

1. `rust` and `runtime`: the checks of `.github/workflows/ci.yml`.
2. `image`: `docker build -t rwire-sites:$CI_COMMIT_SHA .` on the deploy host.
3. `sites`: `deploy/deploy.sh`:
   - each binary of the new image must answer `/ready` in a throw-away container,
     or the running sites are left untouched;
   - the running image is tagged `rwire-sites:previous` (unless it is the same
     commit, or nothing runs yet);
   - `docker compose up -d --wait` switches to the new image, and rolls back to
     `previous` if the health checks fail;
   - images other than the current and `previous` are removed.

A push that changes no site path (see `.site_rules` in `.gitlab-ci.yml`) runs no
job. `buildkit-prune`, on a schedule, bounds the build cache.

## Recovering

- **A deploy failed and later pushes did not touch a site path:** run a pipeline on
  `main` from the GitLab web UI ("Run pipeline"; path rules are ignored), or re-run
  the `sites` job of the last pipeline that built an image.
- **Roll back by hand** (the manual `rollback` job does the same):

  ```bash
  IMAGE_TAG=previous docker compose -p rwire-sites -f deploy/compose.prod.yml \
    --env-file <env file> up -d --wait
  ```

## What the host provides

Set by the infra team, never in this repository: the env file (the keys of
`.env.example`, plus `WEBSITE_HOST`, `DOCS_HOST`, `DESIGN_SYSTEM_HOST`,
`EXAMPLES_HOST` and `PROXY_NETWORK`), its path in the protected CI variable
`ENV_FILE`, `BUILDKIT_KEEP_STORAGE`, the Traefik routes and certificate resolver,
and the digest of the Docker client image (`DOCKER_CLI_IMAGE` in `.gitlab-ci.yml`).
