# Deploying the rwire sites

The four sites (website, docs, design system, examples) run from one image,
`rwire-sites:<commit sha>`, behind the host's Traefik. The plan is
arte-fact/rwire#47.

## How a push to `main` deploys

A mirror of this repository's `main` on our GitLab runs `.gitlab-ci.yml` a few
minutes after each push:

1. `rust` and `runtime`: the checks of `.github/workflows/ci.yml`.
2. `sites-image`: `docker build -t rwire-sites:$CI_COMMIT_SHA .` on the deploy host.
3. `sites`, automatic: `deploy/deploy.sh`:
   - a late pipeline never puts an older image back: the job stops (and ends green)
     when the running image is a newer commit of `main` than its own, or when the tip
     of `main` is another commit that already has an image (the tip's own pipeline
     deploys it). See "The rule" below;
   - each binary of the new image must answer `/ready` in a throw-away container,
     or the running sites are left untouched (the containers' own health check is
     `/health`: `/ready` answers 503 at capacity);
   - the running image is tagged `rwire-sites:previous` (unless it is the same
     commit, or nothing runs yet);
   - `docker compose up -d --wait` switches to the new image, and rolls back to
     `previous` if the health checks fail;
   - images older than the deployed one are removed, except `previous`; images
     that newer pipelines built and did not deploy yet are kept. Untagged
     (dangling) images of this deployment, such as an earlier `previous`, are
     pruned (`label=rwire.sites=1`).

A push that changes no site path (`.site_paths` in `.gitlab-ci.yml`) runs no job.
If GitLab cannot compare a push with the previous one (after a history rewrite on
GitHub, which the mirror then force-pushes), run a web pipeline on `main` instead:
it ignores the path rules.
The infra team runs a scheduled BuildKit prune that bounds the build cache.

Jobs that build or deploy carry `tags: [raptors]`: an untagged job may land on
another runner, which has no env file and cannot reach the deploy host.

## The newest green pipeline deploys

`sites` runs on its own after `sites-image` (#79; it was manual until the first
deploys were validated). The mirror polls GitHub every 5 minutes and jumps to the
tip of `main`, so merges that land between two polls get no pipeline of their own:
the next pipeline builds and deploys the tip, which contains them.

So a deploy by hand is always **the newest green pipeline on `main`**: re-run its
`sites` job, or run a new pipeline on `main` from the web UI. Re-running an older
pipeline's `sites` job is a harmless no-op once a newer site change has its image.

**The rule.** A pipeline deploys its image unless:

1. the running image is a newer commit of `main`, one that descends from this pipeline's
   commit (`git merge-base --is-ancestor`, after `git fetch --depth=50 origin main`): the
   log says `running … is newer than …; … not deployed`. Without it, site merges A then C
   followed by a docs-only merge B would let A's late job put A back over C;
2. or the tip of `main` is another commit that already has an image (`rwire-sites:<tip>`):
   then the tip's own pipeline deploys that one (`tip … is newer and has an image`).

Rule 1 fails open, visibly, to rule 2 when it cannot decide:

- `previous` runs (after a rollback): no commit to compare;
- the fetch fails: the log says `fetch failed; the tip rule decides`;
- the running commit is not in the fetched history: the log says `running commit <sha> not
  in the fetched history; the tip rule decides`. The fetch takes the last 50 commits of
  `main`, so a `sites` job delayed by more than 50 merges falls back to the tip rule.

Without `git` in the image both rules are off (`no git: deploy guards disabled`; the pinned
`docker:cli` image ships it). When the tip cannot be read, the job deploys and logs it. A merge that touches no site path (`ETAT.md`, `docs/`, `changelog.d/`) runs
no job and builds no image, so it never stops the previous site change from deploying.

So a green `sites` job may have deployed nothing: after a burst of merges, every
pipeline older than the running image, or whose tip already had an image, stops at the
check. The newest site change deploys.

**Known failure mode.** If the tip's pipeline is cancelled or fails after building its image
(before its `sites` job runs), the older pipelines stop because the tip has an image,
and nothing deploys it: the sites stay one merge behind until the next site merge, or
a web pipeline on `main`.

## First switch to production

Decided by the owner on #47: the first deploy goes straight to the production names
(`rwire.dev`, `docs.rwire.dev`, `design.rwire.dev`, `examples.rwire.dev`), with no
staging names. The switch is announced beforehand, with its time, the rollback, and
these two points:

- Lower the TTL of the four DNS records some time before the switch (at least one old
  TTL ahead), so that the DNS rollback takes effect quickly.
- Between the DNS switch (step 2) and the end of the `sites` run (step 3), the names
  reach the new host before the sites run there: they answer Traefik's 404.

1. **Merge** the implementation PR. (`sites` was manual then, so nothing was deployed.)
2. **DNS switch, by the owner:** the four records point at the new host. The current
   host keeps serving until then, and stays up as the fallback.
3. **Wait** until the four names resolve to the new host (ACME HTTP-01 needs that),
   then **let a pipeline on `main` deploy the sites** — automatic since #128, so there is no
   manual `sites` job to run.
4. **Check** each name: `/ready` answers, and its certificate is a valid one for that
   name, not Traefik's default.

   ```bash
   for host in rwire.dev docs.rwire.dev design.rwire.dev examples.rwire.dev; do
     curl -fsS "https://$host/ready" >/dev/null && echo "$host ready"
     echo | openssl s_client -connect "$host:443" -servername "$host" 2>/dev/null \
       | openssl x509 -noout -subject -issuer -enddate
   done
   ```

5. **Rollback of the switch:** point the DNS records back at the current host.

## Recovering

- **Rule 1 applies to every pipeline, web ones included.** If a failed deploy left a
  newer commit's image running, re-running an older commit's `sites` stops with
  `running … is newer`. To recover, re-run the newest pipeline on `main`, or use the
  manual `rollback` job.
- **A deploy failed and later pushes did not touch a site path:** run a pipeline on
  `main` from the GitLab web UI ("Run pipeline"; path rules are ignored), or re-run
  the `sites` job of the newest pipeline on `main` that built an image.
- **Roll back by hand** (the manual `rollback` job does the same):

  ```bash
  IMAGE_TAG=previous ENV_FILE=<env file> docker compose -p rwire-sites \
    -f deploy/compose.prod.yml --env-file <env file> up -d --wait
  ```

## What the host provides

Set by the infra team, never in this repository:

- **The env file.** Its keys:
  - `WEBSITE_HOST`, `DOCS_HOST`, `DESIGN_SYSTEM_HOST`, `EXAMPLES_HOST`: the
    Traefik host rule of each site;
  - `WEBSITE_URL`, `DOCS_URL`, `DESIGN_SYSTEM_URL`, `EXAMPLES_URL`: read by the
    other sites for their cross links (see `.env.example`);
  - `PROXY_NETWORK`: the external network of the host's Traefik (also its
    `traefik.docker.network`, so Traefik never picks another network);
  - `CERT_RESOLVER`: its certificate resolver. Every router names it: with a bare
    `tls`, Traefik would serve its default certificate.
- **Protected CI variables** (the mirror's `main` is protected, or they are not
  injected):
  - `RWIRE_SITES_ENV_FILE`: the env file's path as the job sees it.
- **The Traefik routes**, the resource group `rwire-sites` and the BuildKit prune
  schedule.
- **The resource group's process mode, `newest_first`** (a latency optimisation: when
  several `sites` jobs wait, the newest runs next). GitLab sets it through its API
  (`PUT /projects/:id/resource_groups/rwire-sites` with `process_mode=newest_first`);
  `.gitlab-ci.yml` has no key for it (set on the project). The tip check in
  `deploy.sh` keeps the order without it.

## Traefik and certificates

Each site is one router and one service (`rwire-web`, `rwire-docs`,
`rwire-design-system`, `rwire-examples`) on the `websecure` entrypoint; the
entrypoint already redirects HTTP to HTTPS, so no redirect middleware. Each
container listens on 9000.

Certificates come from ACME with the HTTP-01 challenge, one per host name (no
wildcard). A host name must already resolve to the deploy host when its first
request arrives, or the certificate is not issued: set the DNS record before
adding the name to the env file and deploying.

**DNS before the router.** A host name's DNS record must point at the deploy host
*before* its Traefik router exists (that is, before the name is in the env file and
a deploy runs). Otherwise every ACME HTTP-01 attempt fails, and Let's Encrypt allows
only 5 failed validations per host name per hour. Traefik also keeps the failure
until that site's container restarts. The lever is restarting that one container,
once the name resolves to the deploy host — not Traefik.
