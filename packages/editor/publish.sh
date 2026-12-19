#!/usr/bin/env bash
# Stage @mempipe/deckify-editor on npm at the version in package.json. It
# reaches npm when a maintainer approves it on npmjs.com, with two-factor
# authentication.
#
#   packages/editor/publish.sh
#
# The workflow in .github/workflows/publish-editor.yml runs this, and npm
# trusts that workflow without a token. Run it by hand only for a publish the
# workflow cannot make, signed in with `npm login`, from a clean checkout of
# main as pushed. `--dry-run`, its one option, shows what would ship, from any
# commit.
set -euo pipefail
cd "$(dirname "$0")"

if [ -n "$(git status --porcelain)" ]; then
  echo "The checkout has uncommitted changes. Publish from a clean checkout of main." >&2
  exit 1
fi

# Nothing else reaches npm, which would read a later --no-dry-run or a
# tarball's path in a way the checks here do not.
case "$*" in
  "") dry_run=false ;;
  --dry-run) dry_run=true ;;
  *)
    echo "Usage: publish.sh [--dry-run]" >&2
    exit 1
    ;;
esac
# A version is never replaced, so it must be built from a commit on main.
if [ "$(git rev-parse HEAD)" != "$(git ls-remote origin refs/heads/main | cut -f1)" ]; then
  if [ "$dry_run" = false ]; then
    echo "The checkout is not main as pushed to origin. Publish from there." >&2
    exit 1
  fi
  echo "The checkout is not main as pushed to origin, so only a dry run goes ahead." >&2
fi

name=$(node -p "require('./package.json').name")
version=$(node -p "require('./package.json').version")
if npm view "$name@$version" version >/dev/null 2>&1; then
  echo "$name@$version is already on npm. Raise the version in package.json first." >&2
  exit 1
fi

# Build, then run every check the package has, so what is published passed them.
# The module's notices are checked against the generator, and its dependencies'
# licenses against the allow list, in the crate that holds them. --force builds
# again rather than trust outputs a cached run left, which may have been edited.
moon run --force editor:test editor:types deckify-cli:test deckify-cli:licenses

if grep -rqF -- "$HOME" dist; then
  echo "dist/ holds a path under $HOME, which would name this machine. Nothing was published." >&2
  exit 1
fi

# npm, not pnpm: npm makes the exchange with GitHub that trusted publishing needs.
# The trusted publisher allows staging only.
echo "Staging $name@$version with npm $(npm --version)"
if [ "$dry_run" = true ]; then
  npm stage publish --dry-run
else
  npm stage publish
fi
