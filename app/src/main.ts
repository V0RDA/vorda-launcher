import './lib/design/tokens.css';
import './lib/design/base.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { guardNativeMenus } from './lib/logic/contextMenu';

guardNativeMenus();

const app = mount(App, { target: document.getElementById('app')! });

export default app;
