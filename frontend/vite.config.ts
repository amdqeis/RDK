import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig, loadEnv, type Plugin } from "vite";

function googleSiteVerification(token: string): Plugin {
  return {
    name: "google-site-verification",
    transformIndexHtml() {
      if (!token) return [];
      return [
        {
          tag: "meta",
          attrs: {
            name: "google-site-verification",
            content: token,
          },
          injectTo: "head",
        },
      ];
    },
  };
}

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, ".", "");
  const verification = (env.VITE_GOOGLE_SITE_VERIFICATION || "").trim();

  return {
    plugins: [react(), tailwindcss(), googleSiteVerification(verification)],
    server: {
      port: 5173,
      proxy: {
        "/api": {
          target: "http://127.0.0.1:3000",
          changeOrigin: true,
        },
        "/download": {
          target: "http://127.0.0.1:3000",
          changeOrigin: true,
        },
      },
    },
  };
});
