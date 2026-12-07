#!/bin/sh
set -eu
cd "$(dirname -- "$0")"

exec docker load -i lightweight-wol-webui.tar
