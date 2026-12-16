import { expect, open, test } from 'nsh/test';

for (const zh of [true, false]) {
  test(`About links (${zh ? 'zh' : 'en'})`, async () => {
    const app = await open('../App.tsx', {width:960,height:650,locale:zh?'zh-CN':'en-US',modules:{
      'mioclip-native':{'Toolbar.snapshot':JSON.stringify({language:zh?1:2,appearance:0,material:'window',accent:'blue',auto:false,extensions:[],apps:[],sites:[],hotkey:'Ctrl+Alt+Q'})}
    }});
    await app.press(zh?'text:关于':'text:About');
    await app.press(zh?'label:GitHub 仓库':'label:GitHub repository');
    await app.press(zh?'label:MioClip 官网':'label:MioClip website');
    expect(app.openedUrls()[0]).toBe('https://github.com/mioclip/mioclip');
    expect(app.openedUrls()[1]).toBe(zh?'https://mioclip.github.io/zh/':'https://mioclip.github.io/');
  });
}
