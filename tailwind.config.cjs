/** @type {import('tailwindcss').Config} */
module.exports = {
  content: ["./src/**/*.{html,js,svelte,ts}"],
  theme: {
    extend: {
      colors: {
        app: {
          bg: "#0F1115",
          panel: "#171A21",
          raised: "#1F2430",
          border: "#2A3040",
          primary: "#7C5CFF",
          primaryHover: "#8D72FF",
          success: "#2ECC71",
          warning: "#F5A524",
          danger: "#FF5C5C",
          text: "#F5F7FA",
          subtle: "#AAB2C0",
          muted: "#697386"
        }
      },
      fontFamily: {
        sans: ["Segoe UI Variable", "Segoe UI", "Inter", "system-ui", "sans-serif"]
      },
      boxShadow: {
        glow: "0 0 0 1px rgba(124,92,255,0.35), 0 18px 40px rgba(124,92,255,0.18)"
      }
    }
  },
  plugins: []
};
