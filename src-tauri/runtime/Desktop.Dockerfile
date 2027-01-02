FROM node@sha256:deb5d6677935319519001805859a80efb24b45a7e9e291f574809f3b938eba6f
RUN apk add --no-cache xvfb xdotool maim openbox xcalc xclock xsetroot tk font-noto font-misc-misc && command -v wish
USER 65534:65534