#!/bin/sh
# Reconstruit l'aperçu à partir des vrais composants de src/renderer. Demande `bun install` à la racine.
cd "$(dirname "$0")/../../.." || exit 1
rm -rf docs/v2-launcher-da/pages/assets
node_modules/.bin/esbuild docs/v2-launcher-da/pages/apercu.ts --bundle --minify --format=iife --target=es2022 \
  --jsx=automatic --jsx-import-source=preact --loader:.png=dataurl --loader:.webp=file \
  --asset-names=assets/[name] --outdir=docs/v2-launcher-da/pages
