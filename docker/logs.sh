#!/bin/sh
set -eu
cd "$(dirname -- "$0")"

lines=200
case "${1:-}" in
    ''|*[!0-9]*) ;;
    *) lines=$1; shift ;;
esac

exec docker compose logs --follow --tail "$lines" "$@"
