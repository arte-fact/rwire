#!/bin/sh
# Deploys rwire-sites:$IMAGE_TAG (built by the `sites-image` job) behind the host's
# Traefik, run by the `sites` CI job. A candidate that does not answer /ready
# never replaces the running sites; a switch that fails its health checks rolls
# back to rwire-sites:previous.
#
# Needs: IMAGE_TAG (the commit sha), ENV_FILE (the env file, as this job sees it).
set -eu

: "${IMAGE_TAG:?set IMAGE_TAG}"
: "${ENV_FILE:?set ENV_FILE}"
image=rwire-sites
compose() {
    docker compose -p rwire-sites -f deploy/compose.prod.yml --env-file "$ENV_FILE" "$@"
}

# 0. Never go back. A pipeline whose `sites` job runs late (after a newer
#    pipeline's) must not put its older commit back over a newer one. Skip when
#    the running sites already run a commit of `main` that descends from this
#    one. Any doubt (no git, no network, a commit git does not know) deploys,
#    as before this check.
running_sha=""
cid=$(compose ps -q website 2>/dev/null || true)
if [ -n "$cid" ]; then
    running_sha=$(docker inspect --format '{{.Config.Image}}' "$cid" | sed -n "s/^$image://p")
fi
if [ -n "$running_sha" ] && [ "$running_sha" != "$IMAGE_TAG" ] && [ "$running_sha" != previous ] &&
    command -v git >/dev/null; then
    git fetch --quiet origin main || echo "order: cannot fetch main; deploying" >&2
    if git merge-base --is-ancestor "$IMAGE_TAG" "$running_sha" 2>/dev/null; then
        echo "order: $image:$running_sha already runs and is newer than $IMAGE_TAG; skipping"
        exit 0
    fi
fi

# 1. Gate: each binary of the new image must answer /ready on its own, with no
#    Traefik label and no published port.
for site in website: docs:/app/docs design-system:/app/components-docs examples:; do
    name=${site%%:*}
    docs_dir=${site#*:}
    cid=$(docker run -d --rm -e "BIND_ADDR=0.0.0.0:9000" -e "DOCS_DIR=$docs_dir" \
        "$image:$IMAGE_TAG" "rwire-$name")
    ready=no
    for _ in $(seq 30); do
        if docker exec "$cid" curl -fsS "http://127.0.0.1:9000/ready" >/dev/null 2>&1; then
            ready=yes
            break
        fi
        sleep 1
    done
    docker rm -f "$cid" >/dev/null 2>&1 || true
    if [ "$ready" != yes ]; then
        echo "gate: rwire-$name from $image:$IMAGE_TAG did not answer /ready in 30 s; running sites untouched" >&2
        exit 1
    fi
    echo "gate: rwire-$name ready"
done

# 2. Remember the running version, unless it is this one (a redeploy keeps the
#    existing `previous`) or nothing runs yet (first deploy: no rollback target).
running=""
cid=$(compose ps -q website 2>/dev/null || true)
if [ -n "$cid" ]; then
    running=$(docker inspect --format '{{.Config.Image}}' "$cid")
fi
if [ -n "$running" ] && [ "$running" != "$image:$IMAGE_TAG" ]; then
    docker tag "$running" "$image:previous"
    echo "previous: $running"
fi

# 3. Switch, and 4. roll back if the new containers do not become healthy.
if ! IMAGE_TAG=$IMAGE_TAG compose up -d --wait --wait-timeout 60; then
    echo "switch: $image:$IMAGE_TAG unhealthy" >&2
    if docker image inspect "$image:previous" >/dev/null 2>&1; then
        IMAGE_TAG=previous compose up -d --wait --wait-timeout 60
        echo "rollback: $image:previous running again" >&2
    else
        echo "rollback: no previous image (first deploy)" >&2
    fi
    exit 1
fi
echo "switch: $image:$IMAGE_TAG running"

# 5. Remove the images older than this one, except `previous`. Images built
#    after it (by newer pipelines, not deployed yet) are kept.
docker image ls "$image" --filter "before=$image:$IMAGE_TAG" --format '{{.Tag}}' |
    while read -r tag; do
        case "$tag" in
            previous) ;;
            *) docker rmi "$image:$tag" >/dev/null 2>&1 || true ;;
        esac
    done
# An image that lost its last tag (an earlier `previous`, retagged above) is
# now dangling: remove those, and only those of this deployment.
docker image prune -f --filter label=rwire.sites=1 >/dev/null || true
