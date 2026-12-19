// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {documentID,evaluateSplit,linkReports,seenIndex} from '../lib/linkage.mjs'
import {json} from '../lib/core.mjs'
const row=(id,role,groups,url='https://example.org/'+id)=>({id,url,role,groups,finding:'Example claim',locator:'Table 2'})
const r=[row('a','trial',['one']),row('b','extension',['one']),row('c','trial',['two']),row('d','pool',['two','one']),row('e','document',[])]
test('extensions and pooled reports connect original studies through a held-out bridge',()=>{
 const x=linkReports(r)
 assert.equal(x.trialLinks.length,2)
 assert.equal(x.documents,5)
 assert.equal(x.trialLinks[0].originals.length,1)
 const s=evaluateSplit(x.records,['a'],['c'])
 assert.equal(s.blocked,1)
 assert.equal(s.components.length,2)
 assert.deepEqual(s.components[0].members,['a','b','c','d'])
 assert.equal(evaluateSplit(r.filter(x=>x.id!=='d'),['a'],['c']).blocked,0)
 assert.throws(()=>evaluateSplit(r,['a'],['a']))
})
test('normalise document anchors, retain versions and avoid accession conflation',()=>{
 assert.equal(documentID('https://pubmed.ncbi.nlm.nih.gov/123/?dopt=Abstract'),'PMID:123')
 assert.equal(documentID('https://example.org/doc?utm_campaign=aa&rev=1#page=2'),'https://example.org/doc?rev=1')
 assert.notEqual(documentID('https://example.org/doc?rev=2'),documentID('https://example.org/doc?rev=3'))
 assert.throws(()=>documentID('file:///path'))
 const p=seenIndex([['prev',['https://example.org/a#table']]])
 assert.deepEqual(linkReports(r,p).records[0].prior,['prev'])
 const x=linkReports([...r,row('f','document',[],'https://example.org/a#page=2')])
 assert.equal(x.documents,5)
 assert.equal(evaluateSplit(x.records,['b'],['f']).blocked,1)
})
test('missing roots remain visible and invalid population codes fail',()=>{
 const x=linkReports([r[1]])
 assert.equal(x.trialLinks[0].hasOriginal,false)
 for(const item of [row('z','document',['a']),row('z','extension',[]),row('z','pool',['a']),row('z','trial',['a','a'])])
   assert.throws(()=>linkReports([item]))
 assert.throws(()=>linkReports([r[1],r[1]]))
})
test('frozen earlier catalogue can be indexed without network access',()=>{
 const prev=json(new URL('../data/seen.json',import.meta.url))
 assert.equal(prev.rows.length,225)
 assert.ok(seenIndex(prev.rows).size>=300)
})
