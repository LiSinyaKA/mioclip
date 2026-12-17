import { Canvas, Path2D, createAnimatedValue, effect, reduceMotion } from 'nsh';

// MioBox's needle, layer spread and gear motion, plus MioClip-specific glyphs.
const gear = new Path2D("M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.79 1 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z");
type Glyph = 'gauge' | 'layers' | 'filter' | 'chart' | 'settings' | 'info';
export function NavIcon(props: {name: Glyph; active: boolean; replay:()=>number; color:string}) {
  const motion = createAnimatedValue(0);
  let wasActive = props.active;
  let lastReplay = 0;
  effect(() => {
    const active = props.active;
    const tick = props.replay();
    const becameActive = !wasActive && active;
    const replayed = tick !== lastReplay;
    wasActive = active;
    lastReplay = tick;
    if (reduceMotion()) { motion.set(0); return; }
    if (!becameActive && !replayed) return;
    motion.set(0);
    if (props.name==='gauge') {
      void motion.keyframes([0,{offset:.32,value:-1.55},{offset:.72,value:.48},{offset:.88,value:-.14},0],{duration:520});
    } else if (props.name==='settings') {
      void motion.timing(Math.PI/2,{duration:460}).then(({finished})=>{if(finished)motion.set(0);});
    } else {
      void motion.keyframes([0,{offset:.42,value:1},{offset:.76,value:-.18},0],{duration:460});
    }
  });
  return <Canvas style={{width:17,height:17}} draw={(c,dim)=>{
    const scale=Math.min(dim.width,dim.height)/24;
    c.scale(scale,scale);
    c.strokeStyle=props.color;c.fillStyle=props.color;c.lineWidth=1.8;c.lineCap='round';c.lineJoin='round';
    switch(props.name){
      case 'gauge':
        c.stroke(new Path2D('M3.34 19a10 10 0 1 1 17.32 0'));
        c.translate(12,14);c.rotate(motion);c.stroke(new Path2D('M0 0l4 -4'));
        c.beginPath();c.arc(0,0,1.5,0,2*Math.PI);c.fill();break;
      case 'layers':
        c.save();c.translate(0,motion.mul(-2));c.stroke(new Path2D('M12 3l9 4.5-9 4.5-9-4.5Z'));c.restore();
        c.stroke(new Path2D('M3 12l9 4.5 9-4.5'));
        c.translate(0,motion.mul(2));c.stroke(new Path2D('M3 16.5L12 21l9-4.5'));break;
      case 'filter':
        c.stroke(new Path2D('M3 4h18l-7 9v8l-4-2v-6Z'));
        c.translate(0,motion.mul(3));c.stroke(new Path2D('M9 7h6'));break;
      case 'chart':
        c.stroke(new Path2D('M6 20v-6'));
        c.save();c.translate(0,motion.mul(-2));c.stroke(new Path2D('M12 20V5'));c.restore();
        c.translate(0,motion.mul(1.5));c.stroke(new Path2D('M18 20v-10'));break;
      case 'settings':
        c.translate(12,12);c.rotate(motion);c.translate(-12,-12);c.stroke(gear);
        c.beginPath();c.arc(12,12,3.2,0,2*Math.PI);c.stroke();break;
      case 'info':
        c.beginPath();c.arc(12,12,9,0,2*Math.PI);c.stroke();
        c.stroke(new Path2D('M12 12v4'));c.translate(0,motion.mul(-2.5));
        c.beginPath();c.arc(12,8,1.1,0,2*Math.PI);c.fill();break;
    }
  }}/>;
}
