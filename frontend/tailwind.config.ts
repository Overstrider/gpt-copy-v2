import type { Config } from "tailwindcss";

const config: Config = {
  content: ["./src/**/*.{ts,tsx}", "./tests/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        ink: "#161716",
        panel: "#f6f4ef",
        line: "#ded9ce",
        accent: "#0f766e"
      }
    }
  },
  plugins: []
};

export default config;
