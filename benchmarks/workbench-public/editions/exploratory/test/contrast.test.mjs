// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {contrast} from '../lib/contrast.mjs'
import x from '../examples/contrast.json' with {type:'json'}
import source from '../examples/align.json' with {type:'json'}

test('published CL301 estimates vary in precision across correlated visits',()=>{
 assert.deepEqual(x.rows,source.rows.filter(r=>r.source==='R4'))
 const r=contrast(x)
 assert.equal(r.delta,2.76)
 assert.ok(r.excludesZeroAbove>.79&&r.excludesZeroAbove<.80)
 assert.equal(r.grid[89].includesZero,true)
 assert.equal(r.grid[90].includesZero,false)
 for(const pt of r.grid){
   const se1=4.27/1.96,se2=4.35/1.96
   const h=1.96*Math.sqrt(se1*se1+se2*se2-2*se1*se2*pt.rho)
   assert.ok(Math.abs(pt.interval[0]-r.delta+h)<1e-11)
 }
})
test('reject pooled endpoints and preserve a zero difference at perfect correlation',()=>{
 const exact={...x,rows:[x.rows[0],{...x.rows[0],id:'pain64',time:'64 weeks'}]}
 assert.equal(contrast(exact).narrowest.includesZero,true)
 assert.equal(contrast(exact).excludesZeroAbove,1)
 assert.throws(()=>contrast({...x,correlation:[-1,1.1]}))
 for(const patch of [{metric:'HR'},{interval:[-5,9]},{endpoint:'another outcome'},{cohorts:['different']}])
   assert.throws(()=>contrast({...x,rows:[x.rows[0],{...x.rows[1],...patch}]}))
})
