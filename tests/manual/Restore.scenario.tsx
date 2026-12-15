import {open, test} from 'nsh/test';
test('Restore preferences on startup',async()=>{
 const app=await open('../../App.tsx',{width:960,height:830,locale:'zh-CN',colorScheme:'light'});
 await app.press('text:About');
 await app.waitFor('GitHub first');
 await app.screenshot('.nsh/update-priority.png');
 await app.press('text:Settings');
 await app.waitFor('Appearance and language');
 await app.waitFor('label:Purple');
 await app.screenshot('.nsh/settings-restored.png');
 await app.press('text:简体中文');
 await app.press('text:浅色');
 await app.press('label:绿色');
 await app.waitFor('高亮颜色');
 await app.screenshot('.nsh/settings-cn.png');
});
