// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {reuse} from '../lib/reuse.mjs'
import {readFileSync} from 'node:fs'
test('pooled cohort does not merge two disjoint underlying reports',()=>{
 const rows=[['a'],['a','b'],['b']].map((cohorts,i)=>({id:String(i),cohorts}))
 const r=reuse({rows})
 assert.deepEqual(r.inAllLargestSets,['0','2'])
 assert.deepEqual(r.inNoLargestSet,['1'])
 assert.throws(()=>reuse({rows:rows.concat(rows)}))
 assert.throws(()=>reuse({rows:[{id:'unexpected',cohorts:[]}]}))
})
test('enumerate all subsets to independently verify every optimal set count',()=>{
 for(const [k,size] of Object.entries({M:4,R:3,A:3})){
  const read=path=>JSON.parse(readFileSync(new URL(path,import.meta.url)))
  const x=read('../examples/reuse-'+k+'.json'),r=reuse(x)
  const refs=read('../data/'+k+'-direct.json').sources.map(s=>s.id)
  assert.ok(x.rows.every(row=>refs.includes(row.id.split('-')[0])))
  const allowed=[]
  for(let i=0;i<2**x.rows.length;i++){
    const set=x.rows.filter((_,j)=>i&(1<<j))
    const ids=set.flatMap(s=>s.cohorts)
    if(ids.length===new Set(ids).size)allowed.push(set.map(a=>a.id))
  }
  assert.equal(r.maxDisjoint,size)
  assert.equal(Math.max(...allowed.map(s=>s.length)),size)
  const winners=allowed.filter(s=>s.length===size)
  assert.equal(winners.length,r.optimalSets)
  assert.ok(winners.some(w=>w.join()===r.example.join()))
  assert.deepEqual(r.inAllLargestSets,winners[0].filter(id=>winners.every(w=>w.includes(id))))
 }
})
