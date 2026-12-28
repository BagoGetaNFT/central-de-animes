/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{js,jsx}'],
  theme: {
    extend: {
      colors: {
        fundo: '#0b0f17',
        painel: '#121826',
        painel2: '#1a2234',
        borda: '#263247',
        azul: '#3b82f6',
        verde: '#22c55e',
      },
    },
  },
  plugins: [],
};
