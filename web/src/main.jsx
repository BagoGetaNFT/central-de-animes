import React from 'react';
import { createRoot } from 'react-dom/client';
import './index.css';
import App from './App.jsx';
import { dispararAtualizacao } from './api.js';

createRoot(document.getElementById('root')).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);

// Ao voltar pro app, recarrega os dados da tela aberta.
window.addEventListener('focus', dispararAtualizacao);
