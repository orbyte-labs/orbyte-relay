import { defineConfig } from "vite";

// This bundle runs entirely inside a browser or WebView2. Lucide's React
// Server Component boundary has no server counterpart in this target.
export default defineConfig({
  plugins: [
    {
      name: "lucide-browser-entry",
      enforce: "pre",
      transform(source, id) {
        if (
          !id
            .replaceAll("\\", "/")
            .includes("/node_modules/lucide-react/dist/esm/")
        )
          return;
        return source.replace(/^"use client";\s*$/m, "");
      },
    },
  ],
});
