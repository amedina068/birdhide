// Writes script.min.js, which the server embeds. Run it after each change of script.js.
import { readFileSync, writeFileSync } from 'node:fs';
import { minifySync } from 'vite/rolldown/experimental';

const file = (name) => new URL(name, import.meta.url);
const { code, errors } = minifySync('script.js', readFileSync(file('script.js'), 'utf8'), {
    compress: { target: 'es2019' },
    mangle: true,
});
if (errors.length) throw new Error(JSON.stringify(errors));
writeFileSync(file('script.min.js'), `/* Birdhide, MIT license */${code}\n`);
