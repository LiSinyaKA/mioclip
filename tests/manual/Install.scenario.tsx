import {open,test,expect} from 'nsh/test';
import {Toolbar} from 'mioclip-native';
test('install optional-version archive only after confirmation',async()=>{
 const app=await open('../../App.tsx',{width:960,height:760,locale:'zh-CN'});
 const installed=()=>JSON.parse(Toolbar.snapshot()).extensions.some((e:{id:string})=>e.id==='test.unversioned');
 await app.press('text:扩展中心');
 app.onPick(()=>[{name:'Demo.popclipextz',data:new Uint8Array([80, 75, 3, 4, 20, 0, 0, 0, 0, 0, 182, 92, 143, 93, 89, 232, 12, 163, 90, 0, 0, 0, 90, 0, 0, 0, 27, 0, 0, 0, 68, 101, 109, 111, 46, 112, 111, 112, 99, 108, 105, 112, 101, 120, 116, 47, 67, 111, 110, 102, 105, 103, 46, 121, 97, 109, 108, 110, 97, 109, 101, 58, 32, 85, 110, 118, 101, 114, 115, 105, 111, 110, 101, 100, 10, 105, 100, 101, 110, 116, 105, 102, 105, 101, 114, 58, 32, 116, 101, 115, 116, 46, 117, 110, 118, 101, 114, 115, 105, 111, 110, 101, 100, 10, 117, 114, 108, 58, 32, 104, 116, 116, 112, 115, 58, 47, 47, 101, 120, 97, 109, 112, 108, 101, 46, 99, 111, 109, 47, 63, 113, 61, 123, 112, 111, 112, 99, 108, 105, 112, 32, 116, 101, 120, 116, 125, 10, 80, 75, 1, 2, 20, 0, 20, 0, 0, 0, 0, 0, 182, 92, 143, 93, 89, 232, 12, 163, 90, 0, 0, 0, 90, 0, 0, 0, 27, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 1, 0, 0, 0, 0, 68, 101, 109, 111, 46, 112, 111, 112, 99, 108, 105, 112, 101, 120, 116, 47, 67, 111, 110, 102, 105, 103, 46, 121, 97, 109, 108, 80, 75, 5, 6, 0, 0, 0, 0, 1, 0, 1, 0, 73, 0, 0, 0, 147, 0, 0, 0, 0, 0])}]);
 for(const confirm of [false,true]){
  await app.press('label:安装扩展');
  await app.press('text:从本地文件安装');
  await app.waitFor('版本未知');
  expect(installed()).toBe(false);
  await app.press(confirm?'text:确认安装':'text:取消');
  if(confirm)await app.waitFor('已安装 Unversioned');
  else await app.wait(300);
  expect(installed()).toBe(confirm);
 }
});
