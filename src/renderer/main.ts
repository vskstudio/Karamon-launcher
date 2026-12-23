import { mount } from 'svelte';
import './ui/tokens.css';
import './ui/surfaces.css';
import './ui/base.css';
import App from './app/App.svelte';
import { boot } from './app/boot';
import { restoreTheme } from './app/theme';

restoreTheme();
const root = document.getElementById('app');
if (root) mount(App, { target: root });
void boot();
