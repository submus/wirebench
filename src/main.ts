import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';
import { startAnalytics } from './lib/analytics';

startAnalytics();

export default mount(App, { target: document.getElementById('app')! });
