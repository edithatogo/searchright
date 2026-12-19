// SPDX-License-Identifier: Apache-2.0
// node timing.mjs [clock.json]
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
const c=JSON.parse(readFileSync(process.argv[2]??new URL('clock.json',import.meta.url),'utf8'))
const t=x=>Date.parse(c.utc_day+'T'+x+'Z')
let previous=0
let rows=c.phases.map(p=>{
  const start=t(p.at),end=t(p.until)
  assert(start<end&&(!previous||previous===start))
  previous=end
  let blocked=Math.round(p.call_seconds.reduce((s,v)=>s+v,0)*1000)
  let last=start
  for(const [a,b] of p.retrievals){
    assert(t(a)>=last&&t(b)>=t(a)&&t(b)<=end)
    last=t(b)
    blocked+=t(b)-t(a)
  }
  const elapsed=end-start
  assert(blocked>=0&&elapsed>=blocked)
  return {wave:p.wave,route:p.route,values:[elapsed,blocked,elapsed-blocked]}
})
function total(which,wave=0){
  const a=rows.filter(v=>which.includes(v.route)&&(!wave||v.wave===wave))
  return [0,1,2].map(i=>a.reduce((s,v)=>s+v.values[i],0))
}
function line(label,values){console.log([label,...values.map(x=>(x/1000).toFixed(3))].join(','))}
console.log('measure,elapsed_seconds,blocked_seconds,estimated_active_seconds')
for(const [k,v] of Object.entries(c.routes))line(v.replaceAll(',',''),total(k))
for(const wave of [1,2,0]){
  const suffix=wave?' batch '+wave:' overall'
  const direct=total('DCF',wave),assisted=total('BCF',wave)
  line('Direct'+suffix,direct)
  line('Workbench'+suffix,assisted)
  line('Saved'+suffix,direct.map((v,i)=>v-assisted[i]))
}
line('Experiment including direct control',total('BCFD'))
