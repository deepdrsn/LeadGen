/** @type {import('tailwindcss').Config} */
module.exports = {
  content: [
    "./index.html",
    "./src/**/*.{js,ts,jsx,tsx}",
  ],
  safelist: [
    {
      pattern: /(bg|text|border|shadow|ring)-orange-(\d{3})?/,
    },
    {
      pattern: /(bg|text|border|shadow|ring)-(vividorange|frenchroast|softbrown|orangey-greige)/,
    },
    {
      pattern: /orange-button/,
    },
    {
      pattern: /orange-button-outline/,
    },
  ],
  theme: {
    extend: {
      colors: {
        vividorange: '#FF5C00',
        frenchroast: '#3E2407',
        softbrown: '#796758',
        'orangey-greige': '#F7F0E8',
        orange: {
          500: '#FBBF24',
          600: '#F97316',
          700: '#EA580C',
        },
      },
    },
  },
  plugins: [],
}
