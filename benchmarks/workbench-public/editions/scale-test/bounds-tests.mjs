// SPDX-License-Identifier: Apache-2.0
import {strict as assert} from 'node:assert'
import {readFileSync} from 'node:fs'
import {bounds,scenarios} from './bounds.mjs'
const records=JSON.parse(readFileSync(new URL('partners.json',import.meta.url),'utf8')).records
const pct=v=>v===null?null:+(100*v).toFixed(1)
assert.deepEqual(records.map(r=>{const x=bounds(r);return [pct(x.lower),pct(x.upper)]}),[[25.8,71.9],[95.9,95.9],[100,100],[null,null],[0,65],[40,65],[40,88]])
let checked=0
// Independently enumerate possible matched totals in small complete bipartite graphs.
for(let e=1;e<=6;e++)for(let l=0;l<=e;l++)for(let m=0;m<=e-l;m++)for(let u=0;u<=7;u++){
  const item={eligible:e,linked:l,knownMisses:m,unlinked:u}
  let masks=new Set([0])
  for(let j=0;j<u;j++){
    for(const mask of [...masks])for(let k=0;k<e-l-m;k++)masks.add(mask|(1<<k))
  }
  const counts=[...masks].map(z=>l+z.toString(2).split('1').length-1)
  const result=bounds(item)
  assert.equal(result.minLinked,Math.min(...counts))
  assert.equal(result.maxLinked,Math.max(...counts))
  assert(scenarios(item).every(s=>counts.includes(s.completed)))
  checked++
}
assert.equal(bounds({eligible:0,linked:0,unlinked:0}).lower,null)
assert.equal(bounds({eligible:4,linked:2,unlinked:null,knownMisses:1}).upper,0.75)
for(const bad of [{eligible:-1},{eligible:'1'},{eligible:0},{unlinked:-1},{knownMisses:99999},{linked:1.5},{linked:null},{linked:NaN}])assert.throws(()=>bounds({...records[0],...bad}))
console.log('PASS',checked,'enumerated cohorts, 7 examples, 2 boundary tests, 8 invalid inputs')
