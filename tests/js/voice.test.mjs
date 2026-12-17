// The browser voice client's device classification (ui/voice.js). The room's ranking is the seat pack's
// (tests/specs/voice_room.json); this test pins what the page reports into that ranking.
import assert from 'node:assert/strict';
import { micForLabel, outForLabels } from '../../membrane/apps/barest.c1f/ui/voice.js';

assert.equal(micForLabel('MacBook Pro Microphone'), 'mac');
assert.equal(micForLabel('External Microphone'), 'mac');
assert.equal(micForLabel('Shokz OpenComm2 by Shokz'), 'headset');
assert.equal(micForLabel('AirPods Pro'), 'headset');
assert.equal(micForLabel('Pixel 9 microphone'), 'phone');
assert.equal(micForLabel(''), 'mac');

assert.equal(outForLabels(['MacBook Pro Speakers']), 'mac');
assert.equal(outForLabels(['Shokz OpenComm2 by Shokz']), 'headset');
assert.equal(outForLabels(['MacBook Pro Speakers', 'AirPods Pro']), 'headset');
assert.equal(outForLabels([]), 'mac');

console.log('voice: ok');
