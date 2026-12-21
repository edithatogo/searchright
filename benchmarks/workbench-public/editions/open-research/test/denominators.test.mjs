// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {nestedCounts,assessThresholds,armTable,contrastTable} from '../lib/denominators.mjs'
import {parse} from '../lib/csv.mjs'
import {json} from '../lib/core.mjs'
import {fetchCase} from '../lib/workspace.mjs'
const load=()=>json(new URL('../examples/denominators.json',import.meta.url))
test('nested feasible limits match exhaustive cumulative paths for triples of outcomes',()=>{
 const arms=[]
 const n=4
 for(let k=0;k<=n;k++)for(let e=0;e<=k;e++)arms.push({known:k,events:e,assigned:n})
 const paths=[]
 for(let x=0;x<=n;x++)for(let y=x;y<=n;y++)for(let z=y;z<=n;z++)paths.push([x,y,z])
 let contradictions=0,narrowed=0
 for(const a of arms)for(const b of arms)for(const c of arms){
   const rows=[a,b,c]
   const ok=paths.filter(path=>rows.every(({known,events},i)=>path[i]>=events&&path[i]<=events+(n-known)))
   if(!ok.length){assert.throws(()=>nestedCounts(rows),/Incompatible/);contradictions++;continue}
   const xr=rows.map((_,i)=>ok.map(r=>r[i]))
   const range=nestedCounts(rows)
   assert.deepEqual(range,xr.map(x=>[Math.min(...x),Math.max(...x)]))
   if(rows.some(({known},i)=>range[i][1]-range[i][0]<n-known))narrowed++
 }
 assert.ok(contradictions>0&&narrowed>0)
})
test('all six observed contrasts retain treatment order and traceable links',()=>{
 const tables=load()
 for(const table of tables)assert.ok(fetchCase('A1').sources.some(x=>x.id===table.linked))
 const r=assessThresholds(tables)
 assert.deepEqual(r.counts,{complete:3,'impossible on assigned':4,'different numerator on assigned':3,'ambiguous denominator':2})
 const [m,p]=r.results.map(x=>x.rows[1])
 assert.equal(m.nestedDirection,'lower')
 assert.equal(p.nestedDirection,'unresolved')
 assert.deepEqual(p.nestedRangePP.map(n=>n.toFixed(3)),['-1.314','0.882'])
 assert.equal(p.rawDifferencePP.toFixed(3),'-0.537')
 assert.equal(p.printedDifferencePP,-.5)
 assert.equal(p.marginalScenarios[0].firstPositive,8)
 for(const [file,out,n] of [['arms.csv',armTable(r),12],['contrasts.csv',contrastTable(r),6]]){
   assert.equal(parse(out).records.length,n)
   assert.equal(readFileSync(new URL('../audit/'+file,import.meta.url),'utf8'),out)
 }
})
test('reject incompatible percentages, duplicate weeks, changed arms and unsafe URLs',()=>{
 for(const edit of [a=>a.rows[0].treatment.events++,a=>a.rows[1].week=32,
    a=>a.rows[1].treatment.assigned++,a=>a.source='https://user@example.org/']){
   const x=load()
   edit(x[0]);assert.throws(()=>assessThresholds(x))
 }
})
