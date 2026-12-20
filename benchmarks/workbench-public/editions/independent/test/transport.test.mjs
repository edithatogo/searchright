// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {auditPair,rates,scenarios} from '../lib/transport.mjs'
import example from '../examples/rates.json' with {type:'json'}
test('shared trials, incomplete scope and outcome substitution stay visible',()=>{
 const a={id:'first',trials:['alpha'],sources:['publication 1'],population:'P',comparator:'C',outcome:'death',
  horizon:'1 year',measure:'HR',analysis:'randomised',background:'B',design:'parallel'}
 const b={...a,id:'second',trials:['Beta'],sources:['publication 2']}
 assert.equal(auditPair(a,b).status,'review exchangeability')
 const c=auditPair(a,{...b,comparator:'unknown',outcome:'composite',trials:['ALPHA','Beta']})
 assert.deepEqual(c.blockers,['outcome','comparator','trial reuse'])
 assert.throws(()=>auditPair(a,{...b,design:null}))
 assert.throws(()=>auditPair(a,{...b,trials:[]}))
})
test('preserve unit conversions and distinguish relative from absolute effects',()=>{
 const a=rates(example)
 assert.equal(a.ratio,.5)
 assert.equal(a.absolutePer28Days,-.75)
 assert.deepEqual(scenarios(example).map(x=>x.absoluteChange),[-.125,-.75,-1.5])
 assert.deepEqual(rates({...example,intervalDays:28,active:.75,control:1.5}),a)
 for(const patch of [{measure:'proportion'},{intervalDays:0},{basis:'median'},{control:0},{active:-1}]){
  assert.throws(()=>rates({...example,...patch}))
 }
})
