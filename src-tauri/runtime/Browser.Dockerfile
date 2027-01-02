FROM node@sha256:deb5d6677935319519001805859a80efb24b45a7e9e291f574809f3b938eba6f
RUN apk add --no-cache chromium font-noto && chromium-browser --version
USER 65534:65534
