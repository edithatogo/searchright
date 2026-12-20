// SPDX-License-Identifier: Apache-2.0
// node timing.mjs [clock.json] > new-timing.csv
import {readFileSync} from 'node:fs'
import {strict as assert} from 'node:assert'
const runs = JSON.parse(readFileSync(process.argv[2] ?? new URL('clock.json',import.meta.url),'utf8'))
const fields = ['direct_research_D','independent_work_F','serial_estimate','through_collection','through_review_P','net_saved','P_minus_F','supplement','net_if_supplement_credited','net_at_collection']
console.log('batch,'+fields.map(f=>f+'_seconds').join(','))
const total = Array(fields.length).fill(0)
function print(label,values) {
  console.log([label,...values.map(n=>(n/1000).toFixed(3))].join(','))
}
for (const r of runs) {
  assert(/^[A-Za-z0-9_-]+$/.test(r.id))
  const keys = ['D_start','D_end','P_start','F_start','F_end','supplement_start','supplement_end','all_collected','P_end']
  const t = keys.map(k=>Date.parse(r[k]))
  assert(t.every((v,i)=>Number.isFinite(v) && (!i || v>=t[i-1])))
  const [ds,de,ps,fs,fe,ss,se,c,pe] = t
  const d=de-ds, f=fe-fs, x=se-ss, p=pe-ps, serial=d+f, net=serial-p
  const v=[d,f,serial,c-ps,p,net,p-f,x,net+x,serial-(c-ps)]
  print(r.id,v)
  v.forEach((n,i)=>total[i]+=n)
}
print('Total',total)
