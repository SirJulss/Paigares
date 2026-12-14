// Startup: language and theme first, from local storage, then the backend, then the app. A module
// script runs before the first paint of #app, so the page never shows in the wrong language or
// theme; until then the window has the system colours (meta color-scheme in index.html). The
// shell mounts at once: the session and the preferences load while each screen shows its header
// and, after 100 ms, its own skeleton.

import './styles/fonts.css';
import '@paigares/design/tokens.css';
import '@paigares/design/themes.css';
import './styles/base.css';

import { mount } from 'svelte';
import themes from 'virtual:paigares/themes';
import App from './App.svelte';
import { app } from './lib/app.svelte';
import { createBackend } from './lib/connect';
import { startLocale } from './lib/locale';
import { startTheme } from './lib/theme';

const locale = startLocale();
startTheme(themes);

const target = document.getElementById('app');
if (!target) throw new Error('index.html has no #app element');

const backend = await createBackend(locale);
void app.start(backend, locale, themes);
void app.resume();
mount(App, { target, props: { locale } });
