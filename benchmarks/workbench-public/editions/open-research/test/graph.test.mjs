// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {graph,contamination} from '../lib/dependencies.mjs'
import {folds,verifyFolds} from '../lib/folds.mjs'
import {benchmarkPartition,historyGraph,analyseGraph} from '../lib/catalogue.mjs'
const nodes='abcdefghij'.split('').map((id,i)=>({id,title:'fixture '+id,
  project:i%2?'rare':'methods',edition:i<2?'old':'new',urls:['https://example.org/'+(id==='c'?'a#part':id)]}))
const links=[
  {from:'d',to:'c',type:'subset',basis:'follow-up'},
  {from:'e',to:'d',type:'possible reuse',basis:'recruitment'},
  {from:'e',to:'f',type:'topic',basis:'substance'}
]
test('a path explains the conservative hold and preserves source direction',()=>{
 const g=graph(nodes,links)
 const p=g.explain('a','e')
 assert.equal(p.length,3)
 assert.deepEqual(p.map(r=>r.reason.type),['document','subset','possible reuse'])
 assert.equal(p[1].reason.from,'d')
 assert.equal(p[1].from,'c')
 assert.equal(g.explain('a','f'),null)
 assert.deepEqual(g.explain('a','a'),[])
 assert.throws(()=>g.explain('a','no'))
})
test('leakage policy distinguishes exact, possible and topical links',()=>{
 const blocked=[]
 for(const policy of ['document','recorded','cautious','topic']){
   const g=graph(nodes,links,policy)
   blocked.push(contamination(g,['a'],['c','d','e','f']).blocked)
 }
 assert.deepEqual(blocked,[['c'],['c','d'],['c','d','e'],['c','d','e','f']])
 const g=graph(nodes,links)
 assert.deepEqual(contamination(g,['a'],['a']).leaks[0].path,[])
 assert.throws(()=>contamination(g,['a'],['x']))
})
test('exclusions remove entire components, remaining folds never leak',()=>{
 const g=graph(nodes,links)
 const plan=folds(g,{n:3,hold:['a']})
 assert.deepEqual(plan.unused,['a','c','d','e'])
 assert.equal(verifyFolds(g,plan),true)
 assert.throws(()=>folds(g,{n:8,hold:['a']}))
 const leak=structuredClone(plan)
 leak.partitions[0].ids.push(leak.unused.pop())
 assert.throws(()=>verifyFolds(g,leak))
 const forged=structuredClone(plan)
 forged.partitions[0].n++
 assert.throws(()=>verifyFolds(g,forged))
})
test('fold assignments are invariant to input row order and hidden answers',()=>{
 const a=folds(graph(nodes,links),{n:4})
 const b=folds(graph([...nodes].reverse().map(x=>({...x,label:'new'})),[...links].reverse()),{n:4})
 assert.deepEqual(a,b)
})
test('holdout construction does not split a pooled analysis across folds',()=>{
 const {nodes,links}=historyGraph()
 const g=graph(nodes,links)
 const path=g.explain('prior/M2.1','prior/M2.2')
 assert.equal(path.length,2)
 assert.ok(path.every(x=>x.reason.type==='pooled'))
 assert.ok(path.every(x=>x.to==='prior/M2.3'||x.from==='prior/M2.3'))
 const split=benchmarkPartition()
 assert.equal(split.retained,59)
 assert.deepEqual(split.newBlocked,['current/R2.2'])
 assert.deepEqual(split.splits.map(x=>x.n).sort((a,b)=>a-b),[11,12,12,12,12])
 assert.equal(split.groups,198)
 const a=analyseGraph(nodes,links)
 assert.equal(a[3].blocked,10)
 assert.equal(a[3].candidateGroups,37)
})
test('invalid links, malformed URLs, missing records and policies fail',()=>{
 assert.throws(()=>graph(nodes,[{...links[0],from:'x'}]))
 assert.throws(()=>graph(nodes,[{...links[0],from:'c'}]))
 assert.throws(()=>graph(nodes,[{...links[0],basis:''}]))
 assert.throws(()=>graph(nodes,[{...links[0],type:'independent'}]))
 assert.throws(()=>graph(nodes,links,'undefined'))
 assert.throws(()=>graph([{...nodes[0],urls:['bad']}]))
})
