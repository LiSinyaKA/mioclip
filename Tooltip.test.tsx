import { open, test } from 'nsh/test';

for (const scheme of ['light', 'dark'] as const) {
  test(`Toolbar tooltip and click (${scheme})`, async () => {
    const app = await open('./tests/ToolbarFixture.tsx', {width:420, height:43, colorScheme:scheme, platform:'windows'});
    await app.hover('label:复制');
    await app.wait(500);
    await app.screenshot(`.nsh/tooltip-compact-${scheme}.png`);
    await app.press('label:复制');
    await app.waitFor('action-1');
  });
}
