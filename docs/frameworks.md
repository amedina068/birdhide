# Add the script to a framework

In each example, replace `stats.example.com` with the address of your Birdhide server. The script also counts the page changes of a single-page application, so it needs no router code.

## Laravel

Put the tag in the `<head>` of the main layout, for example `resources/views/app.blade.php`:

```blade
@production
    <script defer src="https://stats.example.com/js/birdhide.js"></script>
@endproduction
```

## Next.js

With the App Router, put the script in `app/layout.tsx`:

```tsx
import Script from 'next/script';

export default function RootLayout({ children }: { children: React.ReactNode }) {
    return (
        <html lang="en">
            <body>
                {children}
                <Script src="https://stats.example.com/js/birdhide.js" />
            </body>
        </html>
    );
}
```

## Nuxt

Put the script in `nuxt.config.ts`:

```ts
export default defineNuxtConfig({
    app: {
        head: {
            script: [{ src: 'https://stats.example.com/js/birdhide.js', defer: true }],
        },
    },
});
```

## WordPress

Add this code to the `functions.php` file of a child theme. An update of the parent theme then does not delete the code.

```php
add_action('wp_head', function () {
    if (! is_user_logged_in()) {
        echo '<script defer src="https://stats.example.com/js/birdhide.js"></script>';
    }
});
```

This code does not count the users that logged in to WordPress.

## Shopify

1. In the Shopify admin, open **Online Store**, then **Themes**.
2. Open the menu of the theme, then click **Edit code**.
3. In `layout/theme.liquid`, put the script tag before `</head>`.
4. Click **Save**.

The theme does not control the checkout, so Birdhide does not count the checkout pages.

## Content security policy

If the site has a content security policy, add the server to two directives:

```text
script-src https://stats.example.com;
connect-src https://stats.example.com;
```
