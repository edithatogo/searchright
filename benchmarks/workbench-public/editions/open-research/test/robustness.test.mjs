// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {compatibleCounts,auditRounded,tippingPoint,standardise} from '../lib/robustness.mjs'
const arm=(assigned,known,events)=>({assigned,known,events})
const kind='unadjusted participant proportion'
const near=(x,y)=>assert.ok(Math.abs(x-y)<1e-12,[x,y].join(' vs '))
test('enumerated round-half-up matches analytic inversions including empty sets',()=>{
 for(const digits of [0,1]){
   const unit=10**digits
   for(let n=1;n<110;n++){
     const bins=new Map()
     for(let e=0;e<=n;e++){
       const p=Math.floor((e*200*unit+n)/(2*n))
       if(!bins.has(p))bins.set(p,[])
       bins.get(p).push(e)
     }
     for(let i=0;i<=100*unit;i++){
       const pct=(i/unit).toFixed(digits)
       const r=compatibleCounts(n,pct),v=bins.get(i)??[]
       assert.equal(r.count,v.length)
       assert.deepEqual(r.range,v.length?[v[0],v.at(-1)]:null)
       assert.equal(r.unique,v.length===1?v[0]:null)
     }
   }
 }
})
test('integer boundaries remain precise at large n and at half-units',()=>{
 assert.deepEqual(compatibleCounts(200,'0').range,[0,0])
 assert.deepEqual(compatibleCounts(200,'100').range,[199,200])
 assert.deepEqual(compatibleCounts(200,'1').range,[1,2])
 assert.equal(compatibleCounts(Number.MAX_SAFE_INTEGER,'100.000000').range[1],Number.MAX_SAFE_INTEGER)
 assert.equal(compatibleCounts(3,'33.333333').unique,1)
 assert.equal(compatibleCounts(3,'33.333334').count,0)
 for(const p of ['-2','10.','1e2','1,0','1.2345678','101','100.1','1%',1,null])assert.throws(()=>compatibleCounts(10,p))
})
test('real denominators and plausible spurious reconstruction',()=>{
 assert.equal(compatibleCounts(310,'36.3').count,0)
 assert.equal(compatibleCounts(578,'11.5').count,0)
 assert.equal(compatibleCounts(1130,'11.0').unique,124)
 assert.equal(compatibleCounts(1113,'11.0').unique,122)
 const row={kind,assigned:310,percent:'36.3',minEvaluable:306}
 const result=auditRounded(row)
 assert.equal(result.possibleDenominators[0].n,306)
 assert.deepEqual(result.pair,{events:111,denominator:306})
 assert.equal(auditRounded({...row,minEvaluable:303}).pair,null) // 110 / 303 also fits
 assert.deepEqual(auditRounded({...row,assigned:306}).pair,{events:111,denominator:306})
 assert.throws(()=>auditRounded({...row,kind:'Kaplan-Meier'}))
 assert.throws(()=>auditRounded({...row,minEvaluable:311}))
 assert.throws(()=>auditRounded({...row,assigned:20000}))
})
test('tipping points versus enumeration of every completion of small arms',()=>{
 const arms=[]
 for(let n=1;n<=6;n++)for(let k=0;k<=n;k++)for(let e=0;e<=k;e++)arms.push(arm(n,k,e))
 for(const a of arms)for(const b of arms){
   const thresholds=Array.from({length:b.assigned-b.known+1},(_,i)=>i)
   const out=tippingPoint({treatment:a,control:b,thresholds})
   const possible=Array.from({length:a.assigned-a.known+1},(_,i)=>i)
   for(const row of out.scenarios){
     const diff=x=>(a.events+x)*b.assigned-(b.events+row.controlEventsAdded)*a.assigned
     assert.equal(row.firstNonnegative,possible.find(x=>diff(x)>=0)??null)
     assert.equal(row.firstPositive,possible.find(x=>diff(x)>0)??null)
     assert.equal(row.tie,possible.find(x=>diff(x)===0)??null)
   }
 }
})
test('completions must be integers in the missing set',()=>{
 const opts={treatment:arm(4,3,1),control:arm(4,2,1)}
 for(const thresholds of [[-1],[3],[1.1],[],[0,0]])assert.throws(()=>tippingPoint({...opts,thresholds}))
})
const base={population:'fictional',outcome:'event',horizon:'1 year',basis:'scenario'}
const one={id:'one',weight:3,treatment:arm(10,10,1),control:arm(10,10,3)}
const two={id:'two',weight:1,treatment:null,control:arm(10,10,2)}
test('unsupported arm is left unconstrained, restricted target explicitly changes',()=>{
 const r=standardise({...base,strata:[one,two]})
 near(r.coverage,.75)
 near(r.target.range[0],-.2)
 near(r.target.range[1],.05)
 assert.equal(r.target.knownCaseDifference,null)
 near(r.restricted.knownCaseDifference,-.2)
 const z=standardise({...base,strata:[two]})
 assert.equal(z.coverage,0)
 assert.equal(z.restricted,null)
 const y=standardise({...base,strata:[one,{...two,weight:0}]})
 near(y.target.knownCaseDifference,-.2)
})
test('no observed outcomes, missing strata and duplicate target weights',()=>{
 const r=standardise({...base,strata:[{...one,treatment:arm(1,0,0)}]})
 assert.equal(r.target.knownCaseDifference,null)
 near(r.target.range[0],-.3);near(r.target.range[1],.7)
 for(const strata of [[],[one,one],[{...one,weight:0}],[{...one,weight:-1}],[{...one,treatment:undefined}]]){
   assert.throws(()=>standardise({...base,strata}))
 }
})
