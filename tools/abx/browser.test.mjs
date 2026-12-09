// Browser run of the ABX page (roadmap A3.12). Dev only: not shipped, not in CI,
// not part of the Rust build. Needs Playwright (Apache-2.0); without it the test is skipped.
//   npm install --no-save --no-package-lock playwright
//   npx playwright install chromium
// Run: node --test tools/abx/browser.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import path from 'node:path';
import { readFile } from 'node:fs/promises';
import { fileURLToPath, pathToFileURL } from 'node:url';

let chromium = null;
try {
  ({ chromium } = await import('playwright'));
} catch (e) {
  chromium = null;
}

// A 0.5 s, 8000 Hz, 16-bit mono WAV with a 440 Hz tone.
function wavBytes() {
  const rate = 8000;
  const frames = rate / 2;
  const buf = Buffer.alloc(44 + frames * 2);
  buf.write('RIFF', 0, 'ascii');
  buf.writeUInt32LE(36 + frames * 2, 4);
  buf.write('WAVE', 8, 'ascii');
  buf.write('fmt ', 12, 'ascii');
  buf.writeUInt32LE(16, 16);
  buf.writeUInt16LE(1, 20);
  buf.writeUInt16LE(1, 22);
  buf.writeUInt32LE(rate, 24);
  buf.writeUInt32LE(rate * 2, 28);
  buf.writeUInt16LE(2, 32);
  buf.writeUInt16LE(16, 34);
  buf.write('data', 36, 'ascii');
  buf.writeUInt32LE(frames * 2, 40);
  for (let i = 0; i < frames; i++) {
    const v = Math.round(8000 * Math.sin((2 * Math.PI * 440 * i) / rate));
    buf.writeInt16LE(v, 44 + i * 2);
  }
  return buf;
}

test(
  'the ABX page takes one clip as A and B, answers 16 trials and logs 16 rows',
  { skip: chromium ? false : 'playwright is not installed' },
  async () => {
    const here = path.dirname(fileURLToPath(import.meta.url));
    const url = pathToFileURL(path.join(here, 'index.html')).href;
    const browser = await chromium.launch({
      args: ['--autoplay-policy=no-user-gesture-required'],
    });
    try {
      const page = await browser.newPage({ acceptDownloads: true });
      // Math.random() is 0, so X is A on every trial and "X is A" is always right.
      await page.addInitScript(() => {
        Math.random = () => 0;
      });
      await page.goto(url);
      assert.equal(await page.title(), 'ABX listening test');

      const clip = { name: 'tone.wav', mimeType: 'audio/wav', buffer: wavBytes() };
      await page.setInputFiles('#fileA', clip);
      await page.setInputFiles('#fileB', clip);
      await page.waitForSelector('#ansA:not([disabled])', { timeout: 15000 });
      assert.equal(await page.textContent('#infoA'), 'tone.wav - 0.5 s');
      assert.equal(await page.textContent('#infoB'), 'tone.wav - 0.5 s');

      for (let i = 1; i <= 16; i++) {
        assert.equal(await page.textContent('#trial'), 'Trial ' + i + ' of 16');
        await page.click('#playA');
        await page.click('#playB');
        await page.click('#playX');
        await page.click('#ansA');
      }
      assert.equal(await page.textContent('#trial'), 'Run complete');
      const score = await page.textContent('#result');
      assert.match(score, /^Score: 16 of 16/);

      const [download] = await Promise.all([
        page.waitForEvent('download'),
        page.click('#logBtn'),
      ]);
      assert.equal(download.suggestedFilename(), 'abx-log.csv');
      const text = await readFile(await download.path(), 'utf8');
      const lines = text.trim().split('\n');
      assert.equal(lines[0], 'trial,x_was,answer');
      assert.equal(lines.length, 17);
      assert.equal(lines[16], '16,A,A');
      console.log('abx run: ' + score + '; csv rows: ' + (lines.length - 1));
    } finally {
      await browser.close();
    }
  },
);