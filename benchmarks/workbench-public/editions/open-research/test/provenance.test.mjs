// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {day,days,fingerprint,indexBy} from '../lib/core.mjs'
import {baseline,compareSources,registry,identity,sources} from '../lib/provenance.mjs'

const pm='https://pubmed.ncbi.nlm.nih.gov/26551272/'
const ex={id:'x',url:pm,locator:'Abstract Results',kind:'trial'}
test('prior edition and non-binding topical links',()=>{
  const r=registry()
  assert.equal(r.rows.size,213)
  assert.equal(r.byFamily.size,198)
  assert.equal(r.byRef.size,301)
  const a=r.rows.get('current/A1.1')
  assert.ok(a.related.some(x=>!x.binds&&r.rows.get(x.related).family!==a.family))
  assert.throws(()=>baseline(new URL('../package.json',import.meta.url)),/changed/)
})
test('a repeated source locator is not another independent record',()=>{
  const [result]=compareSources([ex,{...ex,id:'y',url:pm+'?utm_source=archive#results'}])
  assert.equal(result.key,'pmid:26551272')
  assert.ok(result.ids.includes('current/M1.1'))
  assert.deepEqual(result.locators,['x','y'])
})
test('stable document identity keeps version and application selectors',()=>{
  const f='https://www.accessdata.fda.gov/scripts/cder/daf/index.cfm?event=overview.process&ApplNo='
  assert.notEqual(identity(f+'1'),identity(f+'2'))
  assert.notEqual(identity('https://clinicaltrials.gov/study/NCT01234567?version=2'),identity('https://clinicaltrials.gov/study/NCT01234567'))
  assert.equal(identity('https://doi.org/10.1234/ABC'),'doi:10.1234/abc')
  assert.equal(identity('https://pmc.ncbi.nlm.nih.gov/articles/PMC1234/#t3'),'pmc:PMC1234')
  assert.notEqual(identity(pm+'extra'),identity(pm))
})
test('reject missing evidence, duplicate keys and invalid days',()=>{
  assert.throws(()=>sources([{...ex,locator:''}]),/locator/)
  assert.throws(()=>sources([{...ex,url:'http://example.org/'}]),/HTTPS/)
  assert.throws(()=>sources([{...ex,issued:'2024-03-01',accessed:'2024-02-29'}]),/after access/)
  assert.throws(()=>indexBy([ex,ex]),/Duplicate/)
  assert.equal(days('2024-02-28','2024-03-01'),2)
  assert.throws(()=>day('2025-02-29'),/calendar/)
})
test('fingerprints ignore key order but preserve evidence order and explicit nulls',()=>{
  assert.equal(fingerprint({b:2,a:1}),fingerprint({a:1,b:2}))
  assert.notEqual(fingerprint({a:null}),fingerprint({}))
  assert.notEqual(fingerprint([1,2]),fingerprint([2,1]))
  assert.throws(()=>fingerprint([Infinity]),/finite/)
})
