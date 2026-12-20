// The "Answered at hh:mm" line is the viewer's own time (now_view.c1f, `NowView.ans_tz`): the page's bootstrap tells the engine its zone offset, seconds east of UTC, on `Shell:main.tz`.
import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';

const boot = readFileSync(new URL('../../membrane/apps/barest.c1f/ui/boot.js', import.meta.url), 'utf8');
assert.match(boot, /host\.feed\('Shell:main', 'Shell', \{[^}]*tz: -new Date\(\)\.getTimezoneOffset\(\) \* 60/, 'boot.js feeds the viewer\'s zone offset');
console.log('boot tz: ok');
