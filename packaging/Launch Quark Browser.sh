#!/bin/sh
# Linux: double-click (or run) to open Quark Browser in app mode.
# Many file managers can run this directly; otherwise: sh "Launch Quark Browser.sh"
here="$(cd "$(dirname "$0")" && pwd)"
exec "$here/quark" app
