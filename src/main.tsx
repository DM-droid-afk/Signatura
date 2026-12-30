import React from 'react';
import ReactDOM from 'react-dom/client';
import { SettingsProvider } from './lib/SettingsContext';
import { ToastProvider } from './components/Toasts';
import { App } from './App';
import './styles.css';

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <ToastProvider>
      <SettingsProvider>
        <App />
      </SettingsProvider>
    </ToastProvider>
  </React.StrictMode>,
);
