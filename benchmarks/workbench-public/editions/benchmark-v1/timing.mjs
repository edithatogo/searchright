// SPDX-License-Identifier: Apache-2.0
// Recalculate elapsed times, preserving observed completion boundaries.
import fs from 'node:fs';
const read = name => JSON.parse(fs.readFileSync(new URL(name,import.meta.url),'utf8'));
const clock=process.argv[2]?JSON.parse(fs.readFileSync(process.argv[2],'utf8')):read('clock-utc.json');
const {direct:d,workbench:w,verifyWorkbench:v,correction:c}=clock;
const ms=(s,e)=>{
  const diff=Date.parse(e)-Date.parse(s);
  if(!Number.isFinite(diff)||diff<0)throw Error('Invalid or reversed timestamps');
  return diff;
};
const fmt=x=>x===null?'':(x/1000).toFixed(3);
const pr=(name,d,w)=>console.log([name,fmt(d),fmt(w),fmt(d===null?null:d-w)].join(','));
console.log('stage,direct_seconds,workbench_seconds,direct_minus_workbench_seconds');
if(w.length!==3)throw Error('Three extraction tasks required');
const labels=['Methods','RareBurden','Medicines'];
for(const [i,r] of w.entries()){
  if(r.lastActive){ms(r.start,r.lastActive);ms(r.lastActive,r.end)}
  pr(labels[i]+' extraction',ms(d['start'+i],d['end'+i]),ms(r.start,r.end));
}
const first=w.map(r=>r.start).sort().at(0),last=w.map(r=>r.end).sort().at(-1);
const directFirst=[d.start0,d.start1,d.start2].sort().at(0),directLast=[d.end0,d.end1,d.end2].sort().at(-1);
ms(directLast,d.verifyDirectStart);ms(last,v.start);
pr('Extraction',ms(directFirst,directLast),ms(first,last));
pr('First verification interval',ms(d.verifyDirectStart,d.verifyDirectEnd),ms(v.start,v.end));
pr('Elapsed through first check',ms(directFirst,d.verifyDirectEnd),ms(first,v.end));
if(c){
  ms(v.end,c.start);ms(c.start,c.sent);ms(c.end,c.checked);
  pr('Elapsed including repair and final check',ms(directFirst,d.verifyDirectEnd),ms(first,c.checked));
  pr('Methods correction only',null,ms(c.sent,c.end));
}
