#!/bin/sh
# Writes the released version into the page: name-version.sh PAGE TAG
# The page itself says "Latest release", and keeps saying it where this does not run.
set -eu
page=$1
tag=$2
if ! echo "$tag" | grep -qxE 'v[0-9]+\.[0-9]+\.[0-9]+'; then
    echo "::error::'$tag' is not the tag of a release"
    exit 1
fi
sed -i "s|>Latest release</span>|>Version ${tag#v}</span>|" "$page"
if ! grep -qF ">Version ${tag#v}</span>" "$page"; then
    echo "::error::$page has no place for the version"
    exit 1
fi
