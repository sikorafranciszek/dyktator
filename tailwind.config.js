/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        // Brand: spokojny grafit + akcent czerwieni nagrywania
        ink: {
          50: "#f5f6f8",
          100: "#e7e9ee",
          200: "#cdd1da",
          300: "#a5acbb",
          400: "#7a8294",
          500: "#5a6276",
          600: "#454c5e",
          700: "#363c4d",
          800: "#262b39",
          900: "#181c26",
          950: "#0e1119",
        },
        rec: {
          DEFAULT: "#e0264a",
          dim: "#7a1428",
        },
      },
      fontFamily: {
        sans: [
          "Inter",
          "Segoe UI",
          "system-ui",
          "-apple-system",
          "sans-serif",
        ],
      },
    },
  },
  plugins: [],
};
