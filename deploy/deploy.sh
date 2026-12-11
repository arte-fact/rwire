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

# 0. A late pipeline never puts an older image back.
command -v git >/dev/null || echo "no git: deploy guards disabled" >&2
#    a. The running version, read once (step 2 reuses it).
running=""
cid=$(compose ps -q website 2>/dev/null || true)
if [ -n "$cid" ]; then
    running=$(docker inspect --format '{{.Config.Image}}' "$cid")
fi
#    b. When the running image is a newer commit of `main` (it descends from
#       this pipeline's commit), stop: deploying would go back. When that cannot
#       be decided (`previous` after a rollback, the fetch failing, or a running
#       commit outside the last 50 of `main`), say so and let the tip rule decide.
running_sha=${running#"$image":}
if [ -n "$running" ] && [ "$running_sha" != "$running" ] && [ "$running_sha" != previous ] &&
    [ "$running_sha" != "$CI_COMMIT_SHA" ]; then
    if ! git fetch --quiet --depth=50 origin main 2>/dev/null; then
        echo "fetch failed; the tip rule decides" >&2
    else
        rc=0
        git merge-base --is-ancestor "$CI_COMMIT_SHA" "$running_sha" 2>/dev/null || rc=$?
        if [ "$rc" -eq 0 ]; then
            echo "running ${running_sha} is newer than ${IMAGE_TAG}; ${IMAGE_TAG} not deployed" >&2
            exit 0
        elif [ "$rc" -ne 1 ]; then
            echo "running commit ${running_sha} not in the fetched history; the tip rule decides" >&2
        fi
    fi
fi
#    c. When the tip of `main` is another commit that already has an image, the
#       tip's own pipeline deploys it, so this one stops. A tip with no image (a
#       docs-only merge builds none) lets this one deploy. If the tip cannot be
#       read, deploy anyway and say so (provisional policy).
tip=$(git ls-remote "$CI_REPOSITORY_URL" refs/heads/main 2>/dev/null | cut -f1)
if [ -z "$tip" ]; then
    echo "tip unreadable; deploying ${IMAGE_TAG} anyway (tip not checked)" >&2
elif [ "$tip" != "$CI_COMMIT_SHA" ] && docker image inspect "${image}:${tip}" >/dev/null 2>&1; then
    echo "tip ${tip} is newer and has an image; its pipeline deploys it; ${IMAGE_TAG} not deployed" >&2
    exit 0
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

# 2. Remember the running version (read in step 0), unless it is this one (a
#    redeploy keeps the existing `previous`) or nothing runs yet (first deploy:
#    no rollback target).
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
