# One image that holds your app and Conexus.
#
# Replace the three lines marked YOUR APP with the lines of your app.
# The Conexus builds need glibc, so use a Debian or Ubuntu base image.
# An Alpine base image does not work.

FROM debian:bookworm-slim

# Conexus: one program in /usr/local/bin.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*
RUN curl -fsSL https://raw.githubusercontent.com/terrancemacgregor/conexus/main/install.sh \
    | CONEXUS_INSTALL_DIR=/usr/local/bin sh

# YOUR APP: copy the app into the image.
WORKDIR /app
COPY . /app

# The terms database. Mount a volume here to keep the terms.
ENV CONEXUS_DB=/data/conexus.sqlite
VOLUME /data

COPY start.sh /usr/local/bin/start.sh
RUN chmod +x /usr/local/bin/start.sh

# YOUR APP: the port of the app. Do not add the Conexus port.
EXPOSE 3000

# YOUR APP: the command that starts the app.
CMD ["start.sh", "sleep", "infinity"]
