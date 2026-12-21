// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {bounds,verifyWitness} from '../lib/cohorts.mjs'

const make=(numbers,links=[],target)=>({reports:numbers.map((n,k)=>({id:'abcdefghi'[k],n,basis:'fictional participants'})),
 links:links.map(([type,names,min,max])=>({type,sets:[...names],basis:'test constraint',
 ...(min!=null?{min}:{}),...(max!=null?{max}:{})})),...(target?{target:[...target]}:{})})
test('unknown links never default to disjointness',()=>{
 const r=bounds(make([15,22,33]))
 assert.deepEqual(r.range,[33,70])
 assert.deepEqual(r.repeats,[0,37])
})
test('extension adds no new participants in parent plus extension',()=>{
 const ex=make([12,10,22,33],[['subset','ba']])
 const r=bounds(ex)
 assert.deepEqual(r.range,[33,67])
 assert.deepEqual(r.repeats,[10,44])
 assert.ok(r.max.nodes<100)
 assert.deepEqual(bounds({...ex,target:['a','b']}).range,[12,12])
 assert.deepEqual(bounds({...ex,target:['b']}).range,[10,10])
})
test('partial overlap with bounds, independent arms and equal comparator reuse',()=>{
 assert.deepEqual(bounds(make([10,20],[['intersection','ab',4,8]])).range,[22,26])
 assert.deepEqual(bounds(make([10,20],[['union','ab',22,25]])).repeats,[5,8])
 assert.deepEqual(bounds(make([122,77,148,77],[['equal','bd'],['disjoint','abc']])).range,[347,347])
 assert.deepEqual(bounds(make([370,477],[['union','ab',594,594]])).repeats,[253,253])
})
test('infeasible inputs and interrupted search do not produce certified ranges',()=>{
 for(const f of [make([5,6],[['equal','ab']]),make([5,6],[['subset','ba']]),
   make([2,2,2],[['equal','ab'],['equal','bc'],['disjoint','ac']]),
   make([2,3],[['union','ab',0,1]])]){
   const r=bounds(f)
   assert.equal(r.status,'infeasible');assert.equal(r.range,null)
 }
 const r=bounds(make([5,7,8]),{limit:1})
 assert.equal(r.status,'unresolved');assert.equal(r.range,null)
})
test('report and witness errors cannot be silently reconciled',()=>{
 for(const f of [make([2,2],[['subset','ac']]),make([1],[['disjoint','aa']]),
   make([1,2],[['equal','ab',1]]),make([1,2],[['union','ab']]),
   make([1,2,3],[['subset','abc']]),make([2],[],'z'),make([2.1])])assert.throws(()=>bounds(f))
 const f=make([3,4],[['subset','ab']]),a=bounds(f).min.incumbent
 assert.ok(verifyWitness(f,a))
 assert.throws(()=>verifyWitness(f,{...a,value:5}),/Wrong union/)
 assert.throws(()=>verifyWitness(f,{...a,witness:[{members:['a'],n:3},{members:['b'],n:4}]}),/Subset/)
})
// Enumerate subsets of a labelled finite universe independently of the atom solver.
// At most six people. No population assumptions except the supplied marginals.
function oracle(f){
 const total=f.reports.reduce((s,r)=>s+r.n,0),universe=1<<total
 const count=x=>x.toString(2).split('1').length-1
 const options=f.reports.map(r=>Array.from({length:universe},(_,i)=>i).filter(m=>count(m)===r.n))
 const union=(sets,d)=>sets.reduce((v,k)=>v|d[k],0)
 const matches=(l,d)=>{
   const vals=l.sets.map(x=>d[x])
   const together=count(vals.reduce((a,b)=>a&b))
   const any=count(union(l.sets,d))
   switch(l.type){
     case 'disjoint':return any===vals.reduce((s,x)=>s+count(x),0)
     case 'equal':return vals.every(x=>x===vals[0])
     case 'subset':return (vals[0]&vals[1])===vals[0]
   }
   const actual=l.type==='union'?any:together
   return actual>=(l.min??0)&&actual<=(l.max??Infinity)
 }
 const answer=new Set()
 // Relabel the first set without loss of generality.
 for(const a of options[0].slice(0,1))for(const b of options[1])for(const c of options[2]){
   const d={a,b,c}
   if(f.links.every(l=>matches(l,d)))answer.add(count(union(f.target??['a','b','c'],d)))
 }
 return answer.size?[Math.min(...answer),Math.max(...answer)]:null
}
test('solve three-set constraints against direct labelled-person enumeration',()=>{
 let n=0
 for(const a of [1,2])for(const b of [1,2])for(const c of [1,2]){
   for(const l of [[],[['subset','ab']],[['disjoint','ba']],[['equal','ca']],[['union','bc',1,2]],
     [['intersection','bc',1,1]],[['intersection','abc',0,0]],[['union','abc',2,3],['disjoint','ac']]]){
     for(const r of [[],[['disjoint','cb']],[['intersection','ab',1]],[['subset','ca']]]){
       for(const target of ['ac','abc']){
         const f=make([a,b,c],[...l,...r],target)
         const actual=bounds(f)
         assert.notEqual(actual.status,'unresolved')
         assert.deepEqual(actual.range,oracle(f),JSON.stringify(f))
         n++
       }
     }
   }
 }
 assert.equal(n,512)
})
