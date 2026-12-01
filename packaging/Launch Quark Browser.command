#!/bin/sh
# macOS: double-click this file to open Quark Browser.
# It runs the `quark` binary sitting next to it in app mode.
here="$(cd "$(dirname "$0")" && pwd)"
exec "$here/quark" app
