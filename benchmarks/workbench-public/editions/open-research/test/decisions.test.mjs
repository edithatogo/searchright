// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {asOf,gap,actionRegister,validateAction} from '../lib/decisions.mjs'

const US={jurisdiction:'US',product:'Example',indication:'First',authorityLevel:'federal'}
const EU={...US,jurisdiction:'EU',authorityLevel:'central'}
const create=(id,type='grant',date='2020-01-01',scope=US)=>({id,type,date,scope,
 effective:['grant','restore','convert','withdraw','revoke','suspend','expand','expire'].includes(type)?date:null,
 known:date,url:scope.jurisdiction==='US'?'https://www.fda.gov/':'https://www.ema.europa.eu/',
 locator:'Fictional example',authority:'Synthetic'})
const start=create('a')
const close=create('b','withdraw','2023-06-15')
const stop=create('c','suspend','2022-01-01')
const resume=create('d','restore','2022-05-01')
const end='2024-12-31'
test('an earlier view excludes future actions but keeps later knowledge separate',()=>{
 const rows=[start,{...close,known:'2023-07-05'}]
 const on='2023-06-30'
 assert.equal(asOf(rows,US,on).conclusion,'authorised')
 assert.equal(asOf(rows,US,on,end).conclusion,'withdrawn')
 const x=asOf(rows,US,'2022-01-01',end)
 assert.equal(x.conclusion,'authorised');assert.deepEqual(x.future,['b'])
})
test('an announced future withdrawal respects the effective date',()=>{
 const a={...close,effective:'2023-08-01'}
 assert.equal(asOf([a,start],US,'2023-07-31').conclusion,'authorised')
 assert.equal(asOf([a,start],US,'2023-08-01').conclusion,'withdrawn')
})
test('an indication or territory cannot borrow another decision',()=>{
 const other={...US,indication:'Second'}
 const rows=[start,{...close,scope:other},create('e','refuse','2023-03-04',EU)]
 assert.equal(asOf(rows,US,end).conclusion,'authorised')
 const x=asOf(rows,other,end)
 assert.equal(x.conclusion,'withdrawn')
 assert.equal(x.firstObservedGrant,null)
 assert.equal(x.issues.length,1)
 assert.equal(asOf(rows,EU,end).conclusion,'unobserved')
})
test('suspension and restoration are distinct from a new grant',()=>{
 const x=asOf([close,resume,stop,start],US,end)
 assert.equal(x.firstObservedGrant,start.date)
 assert.deepEqual(x.history.map(x=>x.to),['authorised','suspended','authorised','withdrawn'])
 assert.equal(x.issues.length,0)
 assert.equal(asOf([start,resume],US,end).conclusion,'unresolved')
})
test('same-day contradictory actions never silently depend on input order',()=>{
 const rows=[start,{...stop,effective:close.date},close]
 for(const order of [rows,[...rows].reverse()]){
   const x=asOf(order,US,end)
   assert.equal(x.conclusion,'unresolved')
   assert.deepEqual(x.issues[0].ids,['b','c'])
 }
 const duplicate=asOf([start,{...start,id:'other-source'}],US,end)
 assert.equal(duplicate.history.length,1)
 assert.equal(duplicate.history[0].ids.length,2)
})
test('undated actions are not assigned the publication date',()=>{
 const a=asOf([start,{...close,effective:null}],US,end)
 assert.equal(a.observedState,'authorised')
 assert.equal(a.conclusion,'unresolved')
 assert.deepEqual(a.pending,['b'])
})
test('a correction changes only the later knowledge view',()=>{
 const newer={...close,id:'b2',effective:'2023-09-01',known:'2023-07-01',supersedes:'b',note:'Corrected effective date'}
 const rows=[start,close,newer]
 assert.equal(asOf(rows,US,'2023-06-30').conclusion,'withdrawn')
 const x=asOf(rows,US,'2023-06-30',end)
 assert.equal(x.conclusion,'authorised')
 assert.deepEqual(x.superseded,['b'])
 assert.throws(()=>actionRegister([...rows,{...newer,id:'b3'}]))
 assert.throws(()=>actionRegister([close,{...newer,scope:{...US,product:'Unrelated'}}]))
})
test('refusals and committee decisions cannot be made operative',()=>{
 for(const type of ['refuse','coordination','opinion','application-withdrawn','recommend','announce']){
   const e=create('e',type)
   assert.equal(asOf([e],US,end).conclusion,'unobserved')
   assert.throws(()=>validateAction({...e,effective:e.date}),/Advisory/)
 }
 assert.throws(()=>validateAction(create('x','grant',end,{...EU,authorityLevel:'coordination'})),/Coordination/)
 assert.throws(()=>validateAction({...start,url:'https://fda.gov.example.org/'}),/host/)
 assert.throws(()=>validateAction({...start,url:'https://www.ema.europa.eu/'}),/host/)
})
test('reported gaps require a common time cut and an explicit match',()=>{
 const us=asOf([start],US,end)
 const eu=asOf([create('eu','grant','2020-03-01',EU)],EU,end)
 const link={product:'Example',indication:'First',basis:'same fictional product'}
 assert.equal(gap(us,eu,link).days,60)
 assert.equal(gap(eu,us,link).days,-60)
 assert.throws(()=>gap(us,eu))
 assert.throws(()=>gap(us,{...eu,on:'2024-01-01'},link))
 assert.equal(gap(us,asOf([],EU,end),link),null)
})
