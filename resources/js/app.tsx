import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

void createInertiaApp({
    title: (title) => (title ? `${title} · Birdhide` : 'Birdhide'),
    progress: { color: '#0f6b66' },
});

// A person with a keyboard or a screen reader goes to the first wrong field.
router.on('error', () => {
    setTimeout(() => document.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus());
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
