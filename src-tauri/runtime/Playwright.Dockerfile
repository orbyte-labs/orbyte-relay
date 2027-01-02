FROM orbyte-relay-browser:1
USER root
RUN node -e 'fetch("https://registry.npmjs.org/playwright-core/-/playwright-core-1.66.1.tgz",{redirect:"error"}).then(r=>r.arrayBuffer()).then(b=>{const data=Buffer.from(b);if(require("crypto").createHash("sha512").update(data).digest("base64")!=="lP5efAl+gYWinAxY57w9Nmrx84KG5xTxwNkMp+wygEFVXHLLjSIoVqRqW0DgJlLcTdr4qOKjyiyMb3tLHxJBAg==")throw Error("Integrity failure");require("fs").writeFileSync("/tmp/pw.tgz",data)})' \
    && mkdir -p /opt/playwright && tar -xzf /tmp/pw.tgz -C /opt/playwright --strip-components=1 && rm /tmp/pw.tgz && node -e 'require("/opt/playwright")'
USER 65534:65534