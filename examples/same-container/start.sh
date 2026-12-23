#!/bin/sh
# Start Conexus in the background, then start the app.
# The app is the main process. When the app stops, the container stops.
set -eu

conexus serve --bind 127.0.0.1:8787 --name "${CONEXUS_NAME:-My app}" &

# Run the command that was given to this script: the app.
exec "$@"
